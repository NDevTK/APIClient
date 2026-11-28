#!/bin/bash
# FREEZE A REVISION SO A GATE'S NUMBER BELONGS TO ONE.
#
# CLAUDE.md §Testing: "a gate run from the WORKING TREE measures a tree that no longer exists." This checkout
# is edited continuously by several agents, so a build reads its inputs at different instants and can assemble
# a program NO REVISION EVER CONTAINED — measured once as a struct read one slot early, segfaulting inside
# strcmp in a DFAIL's own order check. `engine/gate_revision.mjs` reports WHICH revision a number belongs to;
# this script is the other half, which makes the answer be one revision at all.
#
#   engine/frozen_snapshot.sh <revision> <lane-name> [command...]
#
# With no command it prints the snapshot path and exits, so a caller can run whatever it likes inside.
#
# A SNAPSHOT SURVIVES BETWEEN THE COMMANDS ITS OWNER RUNS AGAINST IT. That sentence is the contract, it is new,
# and every one of the three ways it used to be false cost a lane a measurement in a single session:
#   (1) A PEER'S FREEZE TOOK IT. The cleanup loop below reclaimed every snapshot no process was standing in,
#       on every freeze, whether or not this machine needed one byte of it — reproduced here with 2.5 GB free
#       and no output naming the deletion. A snapshot freshly handed to a caller has nobody standing in it.
#   (2) A SHORT COMMAND HOLDS NOTHING EITHER, so passing the command in — which the line above prescribes —
#       protected a lane only while that command ran, and a SEQUENCE of short commands was exposed in every
#       gap between them.
#   (3) ITS OWNER'S OWN NEXT FREEZE TOOK IT, which is the largest of the three and needed no peer at all: the
#       `rm -rf "$DIR"` before the clone asked nothing and carried nothing out, so a lane running two short
#       commands through the prescribed form re-cloned between them and lost the build the first one made.
#       Measured: artifact and object directory both gone on the second invocation, same lane, same revision.
#   (4) ITS OWNER'S OWN EDIT DID NOT SURVIVE, which is (3) outliving the fix to (3): the reuse test below asked
#       only whether the directory was a FAITHFUL COPY of the revision, and answered a modified one by
#       replacing it — so the snapshot survived a lane's two commands and not the EDIT BETWEEN them, which is
#       the one thing CLAUDE.md's prescribed instrument A/B puts there. See the reuse block's own paragraphs.
# Two lanes independently invented workarounds — a private `FROZEN_SNAPSHOT_ROOT`, and folding every check
# into one long command — which is the sign that the CONTRACT was missing rather than that they were careless.
#
# WHAT A MISSING SNAPSHOT DEGRADES INTO IS THE WORST OF IT, AND IT IS NOT THIS SCRIPT'S `cd`. A third lane
# reported its commands running in `/home/user/APIClient` after a `cd` failed, printing `0 warnings` for the
# one tree a freeze exists to escape — a wrong measurement that renders exactly like a right one. The `cd`
# BELOW is not that path and was measured not to be: under `set -e` a failing `cd` exits 1 with the shell's own
# message and `"$@"` never runs (checked directly, and again in this script's own tail shape). The leak is a
# `cd` the CALLER does in its own shell, where a failure leaves the shell in the working tree and the next
# command reads plausibly — CLAUDE.md's `<check>; <act>` non-check, arriving in a tool-call shell whose working
# directory persists. No assert is added here for it, because an assert whose two sides cannot disagree is a
# non-check with a reassuring transcript: `set -e` already gates it. What is done instead is to remove the
# REASON a caller cd's itself, which was (1)-(3) above, and to print the invocation that needs no cd at all.
#
# NAMED AFTER THE LANE AND THE REVISION, NEVER AFTER ITS ROLE. The scratch directory is shared state too: a
# second agent that picks the same obvious name (`frozen/`, `base/`, `before/`) reaches in and moves the bytes
# the snapshot exists to hold still, which is the working-tree defect arriving through the place chosen to
# escape it. It has happened — one lane's clone was clobbered mid-run and it noticed only because its numbers
# stopped reproducing.
#
# AND THE SAME ARGUMENT DOES NOT REACH ONE LEVEL UP TO THE ROOT, WHICH IS THE OBVIOUS FIX AND IS REFUSED HERE.
# `FROZEN_SNAPSHOT_ROOT` already exists and a lane pointing it at its own scratch directory is isolated from
# every peer for free — which is the right ESCAPE HATCH and the wrong DEFAULT, because this file's own closing
# paragraph says why: runs made under different roots accumulate in different directories, nothing in a per-run
# log says so, and a reader globbing for a cross-revision reading UNDER-SAMPLES SILENTLY. A per-lane default
# makes that the normal case rather than the exception. It also breaks the two preservation rules below, which
# are keyed the way they are precisely because lanes SHARE a root: one revision has one artifact, so a second
# lane freezing the same SHA is a `cp -n` no-op instead of a duplicate, and the EVIDENCE logs beside it already
# run to tens of megabytes each. Isolating the lanes would buy safety by making the evidence pool per-lane,
# which is the cost this project is least able to afford. And it would not have closed (3) at all, since that
# one needs no peer. The sharing is deliberate; what was wrong is what the sharing LICENSED.
set -e
# AND THE SCRIPT SEALS ITSELF BEFORE IT DOES ANYTHING, BECAUSE A `.sh` IN THIS CHECKOUT IS DEPLOYED ON WRITE.
# Every argument above is about the TREE a gate measures. This is about the GATE'S OWN BYTES: bash reads a
# script INCREMENTALLY, by byte offset, so a lane editing this file while a freeze runs does not change the next
# freeze -- it changes THIS one, mid-flight, and bash resumes at an offset that now lands in different text.
# MEASURED, on this file, in one session: a freeze launched at 18:28 ran a complete build; a lane wrote this
# file at 18:39:53, growing it from 778 lines to 793; and bash's next read produced
# `frozen_snapshot.sh: line 760: a: command not found` -- a fragment of a word -- and then executed the
# NO-COMMAND arm's closing echoes, so a log carrying a FULL build report ended in
# `act        PROVISIONED, RAN NOTHING`. At 778 lines line 760 is `"$@"`; at 793 it is a comment.
# THAT IS THE ONE LINE THIS SCRIPT'S TAIL EXISTS TO BE, AND IT LIED. CLAUDE.md records the usage-line case --
# a log whose last line describes how to USE the program, read as a finished run -- and rates it as accusing an
# INSTRUMENT rather than a reading. This is strictly worse: that log is EMPTY, so something invites the
# question, and this one is FULL, so nothing does; the discriminator a reader is told to trust is the thing that
# was wrong. A `tail -1` of that log says the gate did nothing, on a run that measured everything.
# SO THE FIX IS A CONSTRUCTION AND NOT A WARNING. The first act is to copy this file to a private per-pid path,
# confirm the copy is BYTE-IDENTICAL to what was read (which is what catches a write landing DURING the copy,
# and is the same `cmp` CLAUDE.md requires of any restore), and `exec` the copy. After that the interpreter's
# bytes are unreachable from the shared tree and no edit can reach this run -- the impossible state made
# impossible rather than documented. The guard variable is what stops it looping, and it carries the ORIGINAL
# path so every message below still names the file a reader would edit.
if [ -z "${FROZEN_SNAPSHOT_SEALED:-}" ]; then
  _self="${BASH_SOURCE[0]}"
  _seal="${TMPDIR:-/tmp}/frozen_snapshot.sealed.$$.sh"
  if ! cp -- "$_self" "$_seal"; then
    echo "REFUSING: could not seal $_self at $_seal -- a gate whose own bytes a peer can rewrite mid-run is" \
         "how a full build log came to end in 'RAN NOTHING'" >&2
    exit 1
  fi
  if ! cmp -s -- "$_self" "$_seal"; then
    rm -f -- "$_seal"
    echo "REFUSING: $_self changed while it was being sealed, so the copy is not the script that was read." \
         "Something is writing it right now; re-run once that lane has committed." >&2
    exit 1
  fi
  FROZEN_SNAPSHOT_SEALED="$_self" FROZEN_SNAPSHOT_SEAL="$_seal" exec bash "$_seal" "$@"
fi
# THE SEAL IS THIS INVOCATION'S OWN TEMPORARY AND NOTHING ELSE MAY BE REMOVED HERE, which is why the trap names
# the VARIABLE the parent set rather than `$0`: `$0` is the seal today and is whatever a future edit makes it,
# and an `rm` in a trap is not the place to find that out. The removal is gated on the variable being non-empty.
if [ -n "${FROZEN_SNAPSHOT_SEAL:-}" ]; then
  trap 'rm -f -- "$FROZEN_SNAPSHOT_SEAL"' EXIT
fi
REV="$1"; LANE="$2"; shift 2 || true
SRC=$(git rev-parse --show-toplevel)
# The provisioned toolchain (emsdk, wpt, node_modules) is untracked and lives only in the main working tree, so a
# snapshot launched from a linked worktree takes it from there, never from the worktree it was launched in.
TOOLS=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
ROOT="${FROZEN_SNAPSHOT_ROOT:-${TMPDIR:-/tmp}/apiclient-frozen}"
mkdir -p "$ROOT"

# THE OBJECT STORE IS SHARED BY EVERY SNAPSHOT AND LIVES OUTSIDE ALL OF THEM, WHICH IS WHAT MAKES A FREEZE AT A
# NEW REVISION INCREMENTAL. `engine/build.mjs` names objects by the HASH of everything that decides their bytes
# — the compiler's own version text, the flag set, the source, and every header that compile recorded itself as
# having read — so `<id>.o` existing is a FACT about an input set rather than a guess about a clock. A snapshot
# at a second revision therefore computes the SAME name for every file that did not move and a DIFFERENT name
# for every file that did, which is the whole of the mechanism: there is nothing here to be stale about.
#
# BESIDE THE SNAPSHOTS AND ON THEIR DEVICE, SO `root_avail_mb` IS ANSWERING ABOUT THE RIGHT FILESYSTEM. The
# reclaim loop below sheds snapshots because THIS device is short; a store on another one would make that loop
# free bytes the store cannot use, which is one question answered about two filesystems. It is NOT under
# `snap-*`, so the candidate glob does not mistake it for a snapshot.
#
# EXPORTED RATHER THAN SYMLINKED INTO THE SNAPSHOT, and the choice is argued at the objdir block below.
#
# A LANE THAT WANTS A PRIVATE STORE SETS IT, exactly as `FROZEN_SNAPSHOT_ROOT` works and with the same cost that
# file's own closing paragraph states for that one: a private store starts cold and shares its warmth with
# nobody. Per-lane is the right escape hatch and the wrong default.
STORE="${APICLIENT_OBJ_STORE:-$ROOT/objstore}"
mkdir -p "$STORE"
export APICLIENT_OBJ_STORE="$STORE"

# RESOLVE EVERY REVISION IN THE PARENT, BEFORE CLONING, AND PASS THE SHA.
# A clone's `origin/*` is built from the source repository's LOCAL branches, not from its remote-tracking ones,
# so inside a snapshot `origin/main` means "the parent's local main" — which in a shared checkout is whatever a
# lane committed and has not pushed. A baseline frozen "at origin/main" can therefore be the very commit you
# are measuring against, and the before/after is then one revision compared with itself: both sides identical,
# every column unchanged, and nothing saying the comparison was empty.
SHA=$(git -C "$SRC" rev-parse --verify "$REV^{commit}")
DIR="$ROOT/snap-$LANE-$(echo "$SHA" | cut -c1-8)"

# A SNAPSHOT WITH A LIVE READER IS NOT STALE, IT IS IN USE. This question once went unasked and the loop below
# deleted a snapshot while that snapshot's OWN gate was still reading it: the run did not fail, it reported
# hundreds of "No such file or directory" lines and a destroyed measurement arrived looking like a compile
# result for a corpus. Ask the KERNEL which paths are open rather than guessing from mtime — a corpus run reads
# its tree in bursts and can look idle for minutes. `fuser -m` is the wrong question: it asks about the
# FILESYSTEM the directory sits on, so it answers "in use" for every snapshot and frees nothing.
#
# IT IS A FUNCTION NOW BECAUSE THERE ARE TWO PLACES THAT DELETE A SNAPSHOT AND ONLY ONE OF THEM ASKED. The
# other is this script's own delete of its target before cloning, which destroyed whatever stood there without
# asking anything at all — the shape CLAUDE.md records as two concurrent freezes into one path whose
# `git clone`s destroyed each other's pack files and left a tree PRESENT ENOUGH TO BUILD FROM with its `.git`
# absent. One question, asked at every site that deletes, is the fix; a second correct answer written beside
# the first is how two sites drift.
# The running executable is asked too: a fixture run that execs the snapshot's binary by absolute path, with its
# cwd elsewhere, stands in the snapshot as much as one that cd'd into it.
snapshot_is_live() {
  { ls -l /proc/*/cwd 2>/dev/null; ls -l /proc/*/exe 2>/dev/null; ls -l /proc/*/fd/* 2>/dev/null; } \
    | sed 's/.*-> //' | grep -qF "$1"
}

# LAST USE IS THE NEWEST MTIME ANYWHERE IN THE TREE, and it is the one thing a short command leaves behind.
# This is NOT the mtime question the liveness gate above rightly refuses: that one asks "is someone reading
# this RIGHT NOW", which mtime cannot answer because a reader writes nothing. This asks "when was this last
# touched at all", which is the only ordering key available and which a build, a checkout and a gate all move.
# The directory's own mtime is not it — a build writing `extension/lib/qjs` or a stage log does not touch the top
# level. That example used to be `engine/.work/obj`, and it is replaced rather than dropped because the CLAIM is
# unchanged and only the instance moved: objects now land in the shared store outside this snapshot, so that one
# path stopped being written here at all. A deep write still happens on every build and is still the answer.
# Measured on a live snapshot: top-level mtime 1789649354, deepest mtime 1789649435, eighty-one seconds apart
# and the deeper one the true answer. Costs ~15 ms on a populated snapshot, so it is affordable per candidate.
# A tree with no entries answers 0 and sorts first, which is the right answer for a directory holding nothing.
snapshot_last_use() {
  find "$1" -printf '%T@\n' 2>/dev/null | awk 'BEGIN{m=0} $1>m{m=$1} END{printf "%d\n", m}'
}

snapshot_size_mb() { du -sm "$1" 2>/dev/null | cut -f1 || echo 0; }
root_avail_mb()    { df -Pm "$ROOT" | awk 'NR==2{print $4}'; }

# A LOG IS EVIDENCE AND THE SNAPSHOT IS NOT, so logs are copied out BEFORE anything is deleted — a destroyed
# snapshot once took the only record of a revision's stage output with it, after the numbers had been quoted.
#
# AND WHICH LOGS ARE PRESERVED IS DERIVED, NEVER HAND-NAMED. An earlier version of this cleanup copied the
# build log and the smoke log BY NAME, and a build writes one log PER STAGE — so every other stage's detail
# was destroyed on the next freeze, silently, while the summary line that quoted it survived. That cost the
# per-stage body of an audit whose category counts had already been reported and could no longer be re-read,
# and it is the hand-picked-list defect this project keeps paying for: a stage added later is preserved by
# nobody and nothing says so. Copy the whole directory of logs the build wrote.
preserve_evidence() {
  local old="$1" tag arev
  tag=$(basename "$old" | sed 's/^snap-//')
  find "$old" -name '*.log' -type f 2>/dev/null | while read -r f; do
    cp -n "$f" "$ROOT/EVIDENCE-$tag-$(basename "$f")" 2>/dev/null || true
  done
  # The built artifact is evidence too: it is the program a revision's measurements drive, and it costs a
  # compile to reproduce. One revision has one artifact, so it is keyed by revision (`ARTIFACT-<rev>`), and its
  # stamp (qjs.mjs.build.json) travels with the bytes so a reader can state which revision it is.
  # Whether an artifact is present is a question about CONTENT (artifact_complete), never about a directory
  # existing: a native build leaves extension/lib/qjs without a wasm, and a copy that fails part-way leaves a
  # directory with less than the program in it. The copy is made under a temporary name and renamed into
  # place, so the final name only ever holds a complete artifact; an incomplete directory standing there from
  # before is replaced.
  if [ -d "$old/extension/lib/qjs" ]; then
    arev=$(basename "$old" | sed 's/.*-//')
    preserve_artifact "$old/extension/lib/qjs" "$arev"
  fi
}

# Whether `$1` holds a whole artifact of revision `$2` (a SHA prefix): the program, its loader and its stamp,
# none empty, with the stamp naming that revision.
artifact_complete() {
  local d="$1" rev="$2"
  [ -s "$d/qjs.wasm" ] && [ -s "$d/qjs.mjs" ] && [ -s "$d/qjs.mjs.build.json" ] &&
    grep -q "\"head\": *\"$rev" "$d/qjs.mjs.build.json"
}

preserve_artifact() {
  local src="$1" arev="$2" dst="$ROOT/ARTIFACT-$2" tmp="$ROOT/.partial-ARTIFACT-$2.$$"
  artifact_complete "$src" "$arev" || return 0
  artifact_complete "$dst" "$arev" && return 0
  rm -rf "$tmp"
  if ! { mkdir "$tmp" && cp -pr "$src/." "$tmp/" && artifact_complete "$tmp" "$arev"; }; then
    rm -rf "$tmp"
    echo "could NOT preserve the artifact of $arev from $src — the copy into $tmp did not complete"
    return 0
  fi
  # A directory under the final name is incomplete here (the test above said so), so it is no artifact.
  if [ -e "$dst" ]; then rm -rf "$dst"; fi
  if mv -T "$tmp" "$dst" 2>/dev/null; then
    echo "preserved artifact of $arev -> $dst ($(du -sh "$dst" 2>/dev/null | cut -f1))"
  else
    # Another freeze renamed its own complete copy into place between the two lines above.
    rm -rf "$tmp"
    artifact_complete "$dst" "$arev" && echo "artifact of $arev already preserved by a concurrent freeze"
  fi
}

# A RECLAMATION LEAVES A NAMEABLE CAUSE BEHIND IT. What this destroys is a path this same script PRINTED to
# somebody, so its absence surfaces in their next command as a missing directory and arrives, per the incident
# above, looking like a compile result rather than like a deletion. One appended line costs nothing and turns
# that into a question with an answer: who reclaimed it, when, and under what pressure.
reclaim_snapshot() {
  local old="$1" why="$2"
  preserve_evidence "$old"
  rm -rf "$old"
  echo "$(date -Is) reclaimed $(basename "$old") by freeze of ${LANE} at ${SHA:0:8} — $why" >> "$ROOT/RECLAIMED.log"
  echo "reclaimed $(basename "$old") — $why"
}

# OUR OWN TARGET IS ANSWERED BY THE SAME QUESTIONS AS ANYBODY ELSE'S, AND IT USED TO BE ANSWERED BY NONE.
# A bare `rm -rf "$DIR"` stood here. It asked nothing about who was standing in that directory and carried
# nothing out of it, so the two rules above — keep what is in use, carry the evidence out first — held for a
# PEER's snapshot and not for the caller's own, which is one question answered two ways depending on who asks.
# Measured: a lane running two short commands through this script's own prescribed form lost the artifact and
# the object directory the first one built, on the second invocation, with no peer involved and nothing said.
#
# REUSE IS THE ANSWER AND IT IS A CONTENT QUESTION, NEVER A PATH ONE. A directory standing at this path is
# worth keeping exactly when it IS what we were about to make: HEAD at the SHA we resolved, no tracked file
# modified, and the engine's fork populated. All three are read from the tree rather than assumed, which is
# why a half-built or re-pointed directory still gets replaced. The build's outputs do not spoil the check —
# `extension/lib/qjs` is untracked and `engine/.work/obj` is ignored, both verified — so a fully built snapshot
# reads as clean and reuse is available precisely when it is worth the most.
#
# AND `no tracked file modified` WAS ONE BIT ANSWERING TWO QUESTIONS, WHICH DESTROYED THE ONE THING IN A
# SNAPSHOT THAT IS NOT RE-DERIVABLE. The paragraph above is right about the question it asks — IS THIS STILL A
# FAITHFUL COPY OF $SHA — and a modified tree is not, so it may not be reused AS one. It is silent about the
# second question the same bit was deciding — HAS ITS OWNER DELIBERATELY MODIFIED IT — so the bit kept what
# the stricter question needed and the looser one was refused with nothing to say it was ever asked, and the
# answer to "somebody edited this" was `rm -rf`.
#
# THAT IS THIS FILE'S OWN RECLAMATION ARGUMENT VIOLATED WORD FOR WORD. A snapshot is sheddable because it is
# RE-DERIVABLE — a clone plus a checkout at a named SHA — and the two things that are not are answered first
# and separately: the liveness gate keeps a run in progress, `preserve_evidence` carries a run's evidence out.
# An EDIT is a third, no SHA names it, and it was the only one nothing asked about.
#
# AND IT DEFEATED THE PROCEDURE CLAUDE.md SENDS EVERY LANE HERE FOR. §AND-THAT-PRESCRIPTION-MANUFACTURES-A-
# HAZARD-IT-DOES-NOT-NAME concludes that an instrument A/B must run INSIDE a snapshot — only there does the
# tool sit in place relative to its own corpus while being unreachable from the shared tree — so editing the
# instrument here IS the prescribed procedure and is exactly what made this tree modified. MEASURED at
# 725d1460 on a private root: freeze, append a marker to `engine/citegen.mjs` in the snapshot, freeze again
# through this script's own prescribed command form — the marker is gone, the command runs against the
# pristine tree, and the AFTER therefore reads identically to the BEFORE, whose only available reading is "my
# change is inert". The `replacing` line was printed, so this was never silent; what it did not say is that
# what went was not re-derivable, and the `revision` line below went on naming $SHA with nothing beside it.
#
# SO ONE FACT, THREE ANSWERS, AND THE THIRD IS THE ONE gate_revision ALREADY SEPARATES: ASKED-AND-CLEAN,
# ASKED-AND-MODIFIED, and NOT ASKED. A `git status` that FAILS is the half-clone shape and is not a claim that
# anything was edited, so it replaces; folding it into "modified" — which the `|| echo dirty` here used to do
# — would now KEEP a directory whose git cannot answer, which is the destroying direction of the same
# conflation. A modified tree at this SHA is REUSED AND KEPT, and the line a reader quotes says so: `revision`
# names the modification count rather than $SHA alone, because a qualification on a NEIGHBOURING line is the
# one a relay drops.
#
# PRINTED RATHER THAN REFUSED, WHICH IS THIS FILE'S OWN ANSWER ONE BLOCK DOWN — the gitlink EDITION DISAGREES
# case prints and does not refuse, because "the honest report of a corpus measured at a different edition is
# the edition, not a failure to measure", and that sentence holds here unchanged. A flat refusal would also
# put the caller straight back on the `cd`-into-the-snapshot workaround this file's head paragraph exists to
# remove the REASON for, which is the one path that degrades into a measurement of the working tree.
# WHAT STILL REFUSES IS THE REQUEST THAT CANNOT BE SERVED AT ALL: modified AND not at $SHA, or modified and
# the fork unpopulated. Keeping the edit and handing back a snapshot OF $SHA are then incompatible, so it
# refuses instead of choosing one silently, and names both exits.
# AND AN OBEDIENT CALLER HAS SOMETHING TO CALL, since a hazard named with no exit is a bug report:
# FROZEN_SNAPSHOT_REPLACE_MODIFIED=1 asks for the replacement deliberately — and it goes through the same
# gated, evidence-preserving, logged delete every other snapshot gets, which is also why the bare `rm -rf`
# that stood at this site is gone. That bare delete was the second of the two delete implementations this
# file's own paragraph above complains about; there is one now, so the questions cannot drift apart again.
#
# RETIREMENT: this record goes when this script cannot destroy modified tracked content at all — when an edit
# is CARRIED OUT the way `preserve_evidence` carries a log out — because the question is then closed by
# construction rather than by an opt-in somebody has to remember not to pass.
#
# AND REUSING THE OBJECT DIRECTORY DOES NOT BREAK THE RULE BELOW THAT MAKES IT PRIVATE AND EMPTY, because that
# rule's argument is about objects compiled from OTHER REVISIONS leaking between snapshots. These are this
# snapshot's own objects, compiled from these sources, at this SHA, shared with nobody. Wiping them here would
# destroy the one thing reuse exists to keep and would put every lane back on the pattern that caused (3).
#
# LIVE IS A REFUSAL RATHER THAN A DELETE, because the only way this path is live is that a second freeze is
# already running into it, which is the pack-file-destroying incident exactly.
#
# RESIDUAL — REUSE READS TRACKED FILES ONLY. `status --untracked-files=no` is what lets a fully built snapshot
# read as clean, and the same flag means an UNTRACKED path a previous command left behind — one that is not a
# build output and not covered by the revision's own ignore rules — survives into the reused tree, so a later
# command can read a tree that is not exactly the revision. The next diff refuses an untracked path that the
# ignore rules AT THIS SHA do not account for, derived from those rules rather than from a list of build
# outputs somebody types, because a typed list is the hand-picked-list defect this file already pays for
# twice. Its absence shows as a command in a reused snapshot reading a file that `git -C <snap> status
# --porcelain` reports as untracked, where the same command in a freshly cloned snapshot of the same SHA
# cannot see it.
REUSE=""
MODIFIED_KEPT=""
MODN=0
if [ -e "$DIR" ]; then
  if snapshot_is_live "$DIR"; then
    echo "REFUSING: $DIR is open or cwd'd by a live process — a second freeze into a path a first is still" >&2
    echo "  using is how two clones destroy each other's pack files. Wait for it, or use another lane name." >&2
    exit 1
  fi
  HEAD_THERE=$(git -C "$DIR" rev-parse HEAD 2>/dev/null || echo none)
  POP=$(ls -A "$DIR/engine/qjs" 2>/dev/null | wc -l)
  # THE ASK IS SEPARATED FROM ITS ANSWER. `|| echo dirty` folded a git that could not be asked into "modified",
  # which was harmless while both replaced and destroys in the other direction now that "modified" is KEPT.
  if MODIFIED=$(git -C "$DIR" status --porcelain --untracked-files=no 2>/dev/null); then ASKED=yes; else ASKED=""; MODIFIED=""; fi
  MODN=$(printf '%s\n' "$MODIFIED" | grep -c . || true)
  USABLE=""
  if [ "$HEAD_THERE" = "$SHA" ] && [ "$POP" -ge 50 ]; then USABLE=yes; fi
  if [ -z "$ASKED" ]; then
    reclaim_snapshot "$DIR" "replaced by this freeze — its own git could not be asked whether anything is modified, which is the half-clone shape and is not a claim that anybody edited it"
  elif [ "$MODN" -eq 0 ] && [ -n "$USABLE" ]; then
    REUSE=yes
    echo "reusing    $DIR — already at $SHA, no tracked file modified, $POP entries in engine/qjs"
  elif [ "$MODN" -eq 0 ]; then
    reclaim_snapshot "$DIR" "replaced by this freeze — HEAD $HEAD_THERE, engine/qjs $POP entries, tracked tree clean so nothing standing here was anybody's edit"
  elif [ -n "${FROZEN_SNAPSHOT_REPLACE_MODIFIED:-}" ]; then
    reclaim_snapshot "$DIR" "replaced by this freeze — $MODN modified tracked file(s) discarded ON REQUEST (FROZEN_SNAPSHOT_REPLACE_MODIFIED)"
  elif [ -n "$USABLE" ]; then
    REUSE=yes
    MODIFIED_KEPT="$MODIFIED"
    echo "reusing    $DIR — at $SHA, with $MODN MODIFIED TRACKED FILE(S) KEPT: an edit is not re-derivable from"
    echo "           a SHA, so it is not this script's to discard. THIS TREE IS NOT $SHA — see 'revision' below."
  else
    echo "REFUSING: $DIR holds $MODN modified tracked file(s) AND is not a usable snapshot of $SHA (HEAD" >&2
    echo "  $HEAD_THERE, engine/qjs $POP entries), so keeping the edit and handing back $SHA are incompatible." >&2
    echo "  An edit is not re-derivable from a SHA, so this script will not choose between them for you:" >&2
    echo "    - use another lane name, which leaves this directory alone; or" >&2
    echo "    - copy out of $DIR what you want to keep; or" >&2
    echo "    - FROZEN_SNAPSHOT_REPLACE_MODIFIED=1 to discard it deliberately (evidence is carried out first)." >&2
    printf '%s\n' "$MODIFIED" | sed 's/^/  /' >&2
    exit 1
  fi
fi

# RECLAIM BECAUSE THE DEVICE IS SHORT, NEVER BECAUSE A FREEZE HAPPENED.
# The loop that stood here deleted EVERY snapshot no process was standing in, on every freeze, whether or not
# this machine needed one byte of it — measured while reproducing the reported defect: a peer's snapshot was
# destroyed with 2.5 GB free, silently, for nothing. That is not a reclamation policy, it is a reflex, and the
# question it was really answering ("do I need this disk?") had never been asked.
#
# A SNAPSHOT IS RE-DERIVABLE AND THAT IS WHAT MAKES SHEDDING ONE HONEST. It is a `git clone --shared` plus a
# detached checkout at a named SHA — seconds, and the SHA names it exactly — so CLAUDE.md's third category
# applies: neither a cap nor a floor, but work whose RECIPE outlives its bytes, where shedding converts
# storage into recomputation and truncates nothing. What is NOT re-derivable is a run in progress and the
# evidence a run produced, which is why those two are answered FIRST and separately: the liveness gate keeps
# the one, and `preserve_evidence` carries the other out before anything goes.
#
# THE ORDER IS LEAST-RECENTLY-USED AND IT IS WHAT CLOSES THE PEER FORMS OF THE DEFECT BY CONSTRUCTION RATHER
# THAN BY A TIMEOUT. Both populations at risk sort NEWEST: a snapshot just handed to a create-then-use caller
# was touched by its own clone, and a snapshot between two short commands was touched by the first of them. A
# snapshot a lane abandoned two days ago has nothing newer than two days in it and sorts first. Age never
# LICENSES a deletion here — it only decides who answers first when the device is short, which is the
# tiebreak-on-what-leaves-first shape rather than a bound. There is deliberately NO age floor: the floor's N
# would be a guess at how long a lane thinks between two tool calls, and it fails in the destroying direction
# exactly when a lane is slow, which is the expensive one.
#
# AND THERE IS DELIBERATELY NO CLAIM FILE. A claim would record the lane, the revision and a creation time;
# the directory NAME already states the first two and the filesystem states the third, so every field of it is
# a second copy of something readable — and its PID would be dead the moment the creating call returned, which
# is the whole population this is about. A mechanism that answers nothing the filesystem does not already
# answer is the write-with-no-reader this project keeps paying for.
#
# WHAT THIS COSTS, STATED RATHER THAN HIDDEN: with room on the device, nothing is reclaimed and snapshots
# accumulate — which is the direction chosen on purpose, because a snapshot wrongly kept costs disk and one
# wrongly destroyed costs a measurement that can arrive looking like a result. When the device IS short and
# every candidate is somebody's, the least-recently-used one still goes; that is the case where something must
# give, and what gives is re-derivable and has had its evidence carried out first.
NEED="${FROZEN_SNAPSHOT_HEADROOM_MB:-}"
CAND=$(while IFS= read -r d; do
         [ -d "$d" ] || continue
         [ "$d" = "$DIR" ] && continue
         printf '%s\t%s\t%s\n' "$(snapshot_last_use "$d")" "$(snapshot_size_mb "$d")" "$d"
       done < <(find "$ROOT" -maxdepth 1 -name 'snap-*' -type d 2>/dev/null) | sort -n)
if [ -z "$NEED" ]; then
  # DEFAULTED FROM WHAT THE DEVICE REPORTS, WHICH HERE IS WHAT A SNAPSHOT ACTUALLY COSTS ON IT. The largest
  # one standing is the observed price of the thing about to be made, so the headroom self-corrects upward the
  # first time a full build fills an object directory, instead of being a number somebody typed. The 1024
  # below is only the answer when there is nothing to observe yet, and it is a POLICY INPUT — overridable per
  # run, and at every value MEMBERSHIP of the snapshot set is untouched, which is what keeps it off §NO BOUNDS.
  NEED=$(printf '%s\n' "$CAND" | awk -F'\t' 'BEGIN{m=0} $2>m{m=$2} END{print m+0}')
  [ "$NEED" -lt 1024 ] && NEED=1024
fi
# THE SHARED OBJECT STORE IS ONE MORE CANDIDATE IN THIS LOOP AND NOT A SECOND POLICY: "do I need this disk?"
# is the same question with one more thing that can answer it, so it gets this loop's headroom and order.
# It is appended after the sort, so it answers last: shedding snapshots costs a clone each, and the store's
# objects cost compiles. It is not in the `NEED` computation, which asks what one snapshot costs.
#
# IT IS PRUNED, NOT SHED, by `engine/objstore_prune.mjs`: least-recently-used objects go until the shortfall
# is covered, and an object a running build pinned never goes, so the store needs no liveness gate of its own.
# Deleting from it cannot produce a wrong answer, because an object's name is a hash of what produced it and
# an absent object is a compile. The pruner is the sibling of this script as invoked, so it is the same
# revision's protocol.
PRUNE="$(cd "$(dirname "$FROZEN_SNAPSHOT_SEALED")" && pwd)/objstore_prune.mjs"
AVAIL=$(root_avail_mb)
echo "reclaim    ${AVAIL}MB free, ${NEED}MB wanted for one snapshot$([ -n "${FROZEN_SNAPSHOT_HEADROOM_MB:-}" ] && echo " (FROZEN_SNAPSHOT_HEADROOM_MB)")"
CAND=$(printf '%s\n' "$CAND"; printf '%s\t%s\t%s\n' "$(snapshot_last_use "$STORE")" "$(snapshot_size_mb "$STORE")" "$STORE")
while IFS=$'\t' read -r lu sz old; do
  [ -n "$old" ] || continue
  [ -d "$old" ] || continue
  if [ "$AVAIL" -ge "$NEED" ]; then
    echo "keeping $(basename "$old") — ${AVAIL}MB free is enough; nothing here is needed"
    continue
  fi
  if [ "$old" = "$STORE" ]; then
    want=$(( sz - (NEED - AVAIL) ))
    [ "$want" -lt 0 ] && want=0
    echo "pruning  $(basename "$old") from ${sz}MB to ${want}MB — ${AVAIL}MB free below the ${NEED}MB one snapshot needs"
    APICLIENT_OBJ_STORE="$STORE" node "$PRUNE" --max-bytes $(( want * 1048576 ))
    echo "$(date -Is) pruned $(basename "$old") to ${want}MB by freeze of ${LANE} at ${SHA:0:8} — ${AVAIL}MB free below ${NEED}MB" >> "$ROOT/RECLAIMED.log"
    AVAIL=$(root_avail_mb)
    continue
  fi
  if snapshot_is_live "$old"; then
    echo "keeping $(basename "$old") — a live process has it open or is cwd'd into it"; continue
  fi
  WHY="${AVAIL}MB free below the ${NEED}MB one snapshot needs; least recently used, last touched"
  WHY="$WHY $(date -Is -d "@$lu" 2>/dev/null || echo "$lu")"
  reclaim_snapshot "$old" "$WHY"
  AVAIL=$((AVAIL + sz))
done <<< "$CAND"
if [ "$AVAIL" -lt "$NEED" ]; then
  echo "WARNING: ${AVAIL}MB free after reclaiming everything reclaimable, below the ${NEED}MB a snapshot needs." >&2
  echo "  Proceeding — the clone below reports its own failure rather than this guessing at one." >&2
fi

# THE CLONE AND THE CHECKOUT REPORT THEIR OWN FAILURES. Both used to send stdout AND stderr to /dev/null, so
# under `set -e` a failure here killed this script with a status and NO OUTPUT AT ALL — which is the exact
# shape recorded one paragraph down for the retired second clone, and the shape this whole file exists to
# prevent: a freeze that never happened, reported by whoever ran it as a snapshot that "did not work".
if [ -z "$REUSE" ]; then
  if ! CLONE_ERR=$(git clone --shared -n "$SRC" "$DIR" 2>&1 >/dev/null); then
    echo "REFUSING: git clone --shared into $DIR failed — $CLONE_ERR" >&2; exit 1
  fi
  if ! CO_ERR=$(git -C "$DIR" checkout --detach "$SHA" 2>&1 >/dev/null); then
    echo "REFUSING: checkout --detach $SHA in $DIR failed — $CO_ERR" >&2; exit 1
  fi
fi
# THE SECOND CLONE THAT USED TO STAND HERE IS RETIRED, AND THE ARGUMENT FOR IT IS KEPT BECAUSE A READER WHO
# RE-DERIVES IT WILL RE-ADD IT. It said: a submodule is TRACKED and still arrives EMPTY, since a clone records
# the gitlink and populates nothing, and the tools GUARD their paths rather than requiring them — so the hole
# is silent and a resolved-of-total prints as a fraction of a population missing its largest member. Every
# clause of that was true while `engine/qjs` was a submodule. It is a TREE now, so the superproject clone above
# populates it, and the second clone became a command that could only FAIL — into a directory the first clone
# had already filled. Under `set -e` that failure killed this script with exit 128 and NO OUTPUT AT ALL, which
# is the shape this file exists to prevent: a gate that produces nothing and says nothing, reported by whoever
# runs it as a snapshot that "did not work" rather than as a freeze that never happened.
#
# THE COUNT GATE BELOW STAYS, and its argument changes rather than going with the clone. It no longer guards
# against a gitlink populating nothing; it guards against this script's own provisioning being wrong in any
# future way at all, which is the half that was never specific to submodules. A cheap check whose subject can
# still be empty is worth keeping after the one cause you knew about is gone.
#
# WHAT IS STILL A SUBMODULE IS `engine/qjs/test262`, declared at the ROOT `.gitmodules` with `update = none`,
# and it DOES arrive empty here — deliberately, since it is a corpus and not a source this build compiles. A
# gate that needs it provisions it itself and says so; nothing below claims it is present.

mkdir -p "$DIR/engine/.work"
rm -rf "$DIR/engine/.work/emsdk" "$DIR/engine/.work/wpt"
# SYMLINK A PURE TOOLCHAIN; give a PRIVATE, EMPTY directory to anything the build WRITES TO.
#
# AND THE OBJECT CACHE IS THE ONE CASE THAT RULE DOES NOT REACH, SO THE STORE IS SHARED AND IS SET AT THE TOP OF
# THIS FILE. The paragraph that stood here is kept verbatim below because it is SOUND about the cache it was
# written against and a reader who re-derives it will re-add it:
#
#   "The object cache reads like part of the toolchain and is part of the MEASUREMENT: sharing it makes every
#    'frozen' snapshot a lie in both directions at once — the build reads objects compiled from other revisions
#    and writes its own back for the next snapshot to read, which is the one input still moving under a gate
#    whose entire product is a number belonging to a revision. A copy is not a fix either, because a copy
#    carries exactly the stale objects that cause it. The price is a full compile per gate run and it is the
#    right price."
#
# EVERY CLAUSE OF THAT WAS TRUE UNDER AN MTIME CACHE, which is what stood in `engine/build.mjs` when it was
# written. The recorded incident is an mtime incident: 13498 objects in an 836 MB directory symlinked into every
# frozen build of a session, found only when a lane's commit changed a STRUCT SIZE — an object reported FRESH
# because its timestamp beat a header's, in another tree. The key is a CONTENT HASH now, over the compiler's own
# version text, the flag set, the source, and every header that compile recorded itself as having read. So
# "objects compiled from other revisions" is TRUE AND HARMLESS: an object from another revision either has the
# SAME inputs, in which case a compiler's output is the same bytes and it IS this revision's object, or it has a
# DIFFERENT NAME and this build cannot reach it. The struct-size case is the first kind inverted — edit a header
# and its bytes hash differently, so every object that read it is RENAMED and the stale one is unreachable.
#
# EXPORTED, NOT SYMLINKED, AND THE RULE ABOVE IS WHY. That rule is about SHAPE — link a toolchain, copy what the
# build writes — and the exception is about CONTENT ADDRESSING, which is invisible at a `ln -s`. A link here
# would put the one line that breaks the rule directly under the line that states it, with its whole
# justification unreadable from either. It is also the shape that puts the shared store inside the blast radius
# of every path operation in this script: `rm -rf` of a symlink is safe TODAY, and one later diff adding a
# trailing slash, a `cp -a`, or a `find -L` reaches through it. An environment variable is reachable by no path
# operation at all. And it keeps `snapshot_last_use` honest: `find` does not follow links, so a build writing
# objects through one would touch NOTHING this script's LRU key can see — degrading the mechanism this file
# argues for at length, for a directory that is not the snapshot's cost anyway.
#
# BOTH LEXBOR ARCHIVES ARE IN THE STORE NOW, AND THE REFUSAL IS KEPT BECAUSE ITS ARGUMENT IS WHAT A READER
# RE-DERIVES. It read: the two archives are each a FIXED FILENAME plus a SIDECAR ID, written IN PLACE, so
# "neither property the store rests on is present: the name carries no identity, so two revisions want the same
# path, and the publish is not atomic, so a second snapshot recompiling the archive overwrites bytes a first may
# be linking". Every clause of that was CONDITIONAL ON SHARING and is still exactly right about what sharing a
# fixed name would do — it was never a description of the state as it stood, because `engine/.work` is INSIDE
# the snapshot, so the archives were per-snapshot and nothing could collide. MEASURED: eleven snapshots at
# eleven revisions each held their own copy of BOTH, and the eleven copies of each were BYTE-IDENTICAL (emcc md5
# 6e20c6c6213074115009a1a16e013b9d, native md5 087d988c845cedde8986261ebf8946d2) — eleven 213-source compiles and
# eleven cmake+makes for two artifacts. That is the cost, and it is what the content name removes.
# EACH IS NAMED `H(what compiled it, with which flags, over which bytes)` AND PUBLISHED BY `rename` FROM A
# TEMPORARY INSIDE THE STORE, so presence IS the statement a sidecar was making, two revisions cannot want one
# path, and neither sidecar survives. THE SOURCE ID ALONE WOULD NOT HAVE DONE for either, which is the half the
# old residual's `liblexbor-<srcid>.o` spelling got wrong: emsdk upgrades IN PLACE, so a source-only name lets
# an archive one compiler emitted answer for another, which is a FALSE HIT rather than a miss.
#
# RESIDUAL — RETIRED, AND ITS DESIGN HALF IS KEPT IN ITS OWN WORDS BECAUSE IT WAS WRONG IN A WAY A READER WILL
# RE-DERIVE. It said the blocker was WHERE THE IDENTITY HELPERS LIVE rather than anything about cmake —
# "`toolchain()`, `unroot` and the `APICLIENT_OBJ_STORE` resolution are all `engine/build.mjs`'s, while that
# archive is built in `engine/lexbor_source.mjs`" — so the diff was "to lift those three out into a module both
# importers read, then name the archive `liblexbor_static-<id>.a` in the store under `H(the compiler CMAKE
# ITSELF PICKS, asked for its version, the cmake flags, lexborSourceId)` and publish it by `rename` from a
# pid-named temporary inside the store. The compiler is the extra parameter the emcc half did not need: cmake
# chooses `cc`, which is not necessarily the `clang` that `NATIVE_TC` names."
# THE KEY WAS RIGHT, THE NAME WAS RIGHT, THE PUBLISH WAS RIGHT, AND `CMAKE CHOOSES cc` IS THE DEFECT IT WARNS
# ABOUT ONE LEVEL UP: it names the compiler by a RULE, and cmake resolves its own from `CMAKE_C_COMPILER`, then
# `$CC`, then a platform candidate list — so a re-derivation of that order is a SECOND COPY of a rule this tree
# cannot be right about, and being wrong about it is exactly the FALSE HIT the sentence above forbids. MEASURED
# on this box: `cc` is `/usr/bin/cc` -> `x86_64-linux-gnu-gcc-13`, whose `--version` first line carries no
# `version` token at all, so even `clang`'s own acceptance regex would have REFUSED the compiler cmake picks.
# `engine/lexbor_source.mjs` CONFIGURES AND THEN READS `CMAKE_C_COMPILER` OUT OF `CMakeCache.txt`, which is
# cmake's own answer about what it picked rather than anybody's model of how it picks.
# AND TWO OF THE THREE WERE NOT LIFTED, WHICH IS WHAT READING THE CALLERS SETTLED. The store resolution moved
# whole, because `engine/wpt.mjs` is the second consumer and could reach no copy of it. `toolchain()` SPLIT
# instead: its version spawn, its `InstalledDir` drop, its refusal and its hash are what a second consumer
# needed, while `cc`, `cwd` and `shell` are how `build.mjs` spawns a compile and are nobody else's business —
# and `unroot` is PASSED rather than moved, because WHICH absolute prefixes may be collapsed is a claim about
# what two checkouts SHARE at that prefix and only a caller knows. Lifting it would have moved `ROOT` and
# `EMSDK` out of `build.mjs` for the benefit of a caller that collapses NOTHING.
#
# THE ONE COLD COST A FROZEN SNAPSHOT STILL PAYS FOR LEXBOR IS A CMAKE CONFIGURE, AND IT IS BOUGHT RATHER THAN
# LEFT OVER — a DECISION and not a residual, because no next diff closes it soundly and a residual that cannot
# name one is prose. A configure's output records WHERE the source was and cmake refuses to reconfigure across a
# move, so it cannot be shared by name; and it is the only thing that can say which compiler this make would
# use. The two alternatives were weighed against the one failure this scheme may not have: PREDICTING cmake's
# choice is the second copy above, and REUSING a previous configure is sound for its directory and not for its
# content, since cmake re-runs itself when `CMakeLists.txt` changes and not when a glob's membership does — so a
# reused build directory can emit an archive missing a translation unit and publish it under a name that claims
# this source. ITS COST IS PRINTED RATHER THAN ARGUED ABOUT HERE: `lexborNativeArchive` reports the configure's
# elapsed milliseconds beside the hit, so the price is read off every log that holds one, at today's cmake on
# today's box, by anyone — which is what a number in a comment can never be.
# RETIREMENT: this record goes when the store itself can be asked what named each artifact in it — a row per
# published name carrying the terms of its key — because a reader then reads a key off the store rather than
# off this paragraph, and the emcc and native halves stop being two accounts a person has to hold at once.
#
# A PRIVATE EMPTY DIRECTORY IS STILL MADE AND THIS LINE STILL DELETES ONE, because a build run in a snapshot
# WITHOUT `APICLIENT_OBJ_STORE` set falls back to it — and those objects are that snapshot's own at that SHA,
# which is why a REUSED snapshot keeps them and a replaced one does not. Nothing about that reading changed.
[ -n "$REUSE" ] || rm -rf "$DIR/engine/.work/obj"
[ -d "$TOOLS/engine/.work/emsdk" ] && ln -s "$TOOLS/engine/.work/emsdk" "$DIR/engine/.work/emsdk"
[ -d "$TOOLS/engine/.work/wpt" ]   && ln -s "$TOOLS/engine/.work/wpt"   "$DIR/engine/.work/wpt"
mkdir -p "$DIR/engine/.work/obj"

# THE DEPENDENCY TREE IS PROVISIONED LIKE THE TOOLCHAIN, AND FOR THE SAME REASON emsdk IS.
# `node_modules/` is .gitignore line 1, so the clone above brings NONE of it, and the build needs it: the Web
# IDL gap audit is a STAGE of `engine/build.mjs`, which spawns `engine/idlgen.mjs`, which reaches
# `engine/idl_members.mjs`'s `import { listAll } from "@webref/idl"` and its `webidl2` beside it. build.mjs's
# own paragraph says that stage "is not skipped when @webref/idl is absent ... a gate that skips itself when
# its input is missing is a gate that silently is not one". Six harness drivers import `puppeteer` the same way.
#
# SYMLINK, BECAUSE THE DECIDING QUESTION IS WHETHER THE BUILD WRITES TO IT AND NOTHING HERE DOES.
# That is the general test one paragraph up — "if it does, it is not a toolchain, it is state" — and it is what
# separates this from the object directory rather than from emsdk. Measured over the tracked tree: no writer
# anywhere under node_modules; every `npm install` occurrence is inside a GENERATED-HEADER STRING LITERAL
# telling a human to regenerate, and the one under testing/ is an error MESSAGE. No stage runs npm and no
# package caches into it. A copy would be the wrong trade twice over: it is the largest thing a snapshot would
# hold, it would inflate the observed per-snapshot headroom above and so reclaim PEERS' snapshots harder, and
# it would freeze only whatever is installed NOW — the same bytes the link gives, privately duplicated.
#
# THE DIRECTORY, NEVER A LIST OF PACKAGES, which would be a second copy of package.json that drifts.
#
# AND THE GATE BELOW IS NOT DECORATION, BECAUSE THE UNPROVISIONED CASE DOES NOT FAIL — IT SILENTLY SUCCEEDS.
# Node resolves a bare specifier by walking PARENT directories, and the last rung of that walk is `/node_modules`
# at the filesystem root. Measured here: that path exists and is a symlink INTO THE SHARED WORKING TREE, so a
# snapshot carrying no node_modules of its own still resolved `@webref/idl` — reading the moving tree under a
# script whose entire product is a number belonging to one revision, with nothing in the snapshot, in this
# output, or in any gate's log saying where the corpus came from. That is the working-tree defect arriving
# through the RESOLVER instead of through a `cd`, and it is machine-dependent: the same freeze where no such
# root symlink exists fails instead, so one script has two behaviours and nothing says which. A count at the
# snapshot's OWN path is the only thing that tells them apart — asking "can node resolve it" cannot, because
# that question passes via the root fallback exactly when this provisioning is broken.
rm -rf "$DIR/node_modules"
if [ -d "$TOOLS/node_modules" ]; then
  ln -s "$TOOLS/node_modules" "$DIR/node_modules"
  NM=$(ls -A "$DIR/node_modules" 2>/dev/null | wc -l)
  if [ "$NM" -lt 1 ]; then
    echo "REFUSING: $DIR/node_modules resolves to nothing — this script's own provisioning is broken, and what" >&2
    echo "  a gate reads instead is whatever the resolver's last rung, /node_modules, happens to point at." >&2
    exit 1
  fi
else
  NM=0
  echo "WARNING: $TOOLS/node_modules does not exist, so nothing was linked and the snapshot has none." >&2
  echo "  The build's Web IDL gap audit stage and every puppeteer driver will fail in it; run npm install in" >&2
  echo "  the source tree. Proceeding — those gates report their own failure rather than this guessing at one." >&2
fi
# RESIDUAL — THE LINK CARRIES WHATEVER IS INSTALLED, NOT THE EDITION THIS REVISION NAMES. package-lock.json is
# tracked, so a SHA names an exact @webref/idl and webidl2, while the link resolves to whatever was last
# installed in the source tree; the two can disagree, and a corpus edition decides what a member list or a
# quotation means. The next diff reads the installed versions against `git show <SHA>:package-lock.json` and
# states the disagreement beside `revision` below, rather than refusing — a refusal would block every freeze on
# a tree nobody has npm installed, and a copy would not close it either, duplicating the same wrong edition.
# Its absence shows as two snapshots at ONE SHA taken either side of an `npm install`, printing identical
# `revision` lines and producing different IDL audit numbers.

# GATE ON THE COUNT — a check whose result nothing branches on is a comment with a pipeline in it.
QN=$(ls -A "$DIR/engine/qjs" 2>/dev/null | wc -l)
if [ "$QN" -lt 50 ]; then
  echo "REFUSING: engine/qjs has $QN entries — the snapshot has a hole where the engine's own fork lives." >&2
  exit 1
fi

# PRINT WHERE THE EVIDENCE GOES, because a reader who wants a cross-revision reading globs for it and a
# glob that misses half the runs UNDER-SAMPLES SILENTLY — the same shape as a truncated search feeding a scope
# list, arriving in the data instead of the query. Runs made under different roots accumulate in different
# directories and nothing in a per-run log says so, so the path is stated rather than assumed.
echo "evidence   $ROOT/EVIDENCE-*.log  (per-revision logs kept when a snapshot is reclaimed)"
echo "reclaimed  $ROOT/RECLAIMED.log   (why a snapshot that is gone went, and to whose freeze)"
echo "snapshot   $DIR"
# THE STORE IS NAMED HERE FOR THE REASON `node_modules` IS NAMED BELOW: an input nobody states is read from
# wherever the resolver finds it, and a `0 to compile (rest cached)` is unreadable without knowing which store
# answered. It is re-made first because a person may have removed it, which costs a compile and nothing else,
# and the path this line prints is the one the build will create and use either way.
# ITS ENTRY COUNT IS THE WARMTH A READER IS ABOUT TO QUOTE: an empty store means the next build is cold, and
# that is a cost rather than a defect, where a build reporting cached units from an EMPTY store would be one.
mkdir -p "$STORE"
echo "objstore   $STORE  ($(ls -A "$STORE" 2>/dev/null | wc -l | tr -d " ") entries, shared by every snapshot;"
echo "           objects are named by a hash of compiler+flags+source+recorded headers, so a hit is this"
echo "           revision's own object and a miss is a compile — see engine/build.mjs's OBJECTS banner)"
echo "           EXPORTED as APICLIENT_OBJ_STORE to the command this script runs. A caller that cd's in and"
echo "           builds by hand gets NO such variable and so a per-snapshot store that starts cold — which is"
echo "           the same reason the 'run it' form below needs no cd, and is a cost rather than a wrong answer."
# THE MODIFICATION GOES ON THE `revision` LINE ITSELF, NOT BESIDE IT. This is the line a reader quotes a
# number against, and a qualification on a neighbouring line is the one a relay drops — so a reused snapshot
# a lane has edited cannot be quoted as though it were the revision. The listing below it is the evidence;
# the count on the line above is the summary, and both are printed because a count that disagrees with its
# own list is a thing a reader can only catch when they have both.
if [ -n "$MODIFIED_KEPT" ]; then
  echo "revision   $SHA + $MODN MODIFIED TRACKED FILE(S) — THIS TREE IS NOT THAT REVISION and no number taken"
  echo "           from it may be quoted against it. What differs from $SHA:"
  printf '%s\n' "$MODIFIED_KEPT" | sed 's/^/             /'
else
  echo "revision   $SHA"
fi
# HOW FAR THIS REVISION IS FROM THE BRANCH, PRINTED AT BOTH ENDS BECAUSE ONLY THE SECOND IS THE NUMBER A
# READER OF THE VERDICT NEEDS. The revision above is chosen when a caller LAUNCHES, and a full build is tens
# of minutes, so a gate's verdict is stale in proportion to HOW LONG THE GATE TOOK -- the more thorough the
# run, the further its subject is from the tree, which is the opposite of what a reader assumes about a long
# gate. Nothing was wrong in the case that produced this: the freeze was correct, the log named its revision
# correctly, and the number belonged to a revision nobody was working on any more.
# Measured, and it cost a whole build: a freeze launched with the branch resolved inline measured a revision
# that was EIGHT commits behind by the time it failed, and one of its two defects named as its repair a thing
# that had LANDED INSIDE THAT WINDOW. A reader acting on that log would have been sent to build it again.
# READ WITHOUT FETCHING, AND IT SAYS SO. A remote-tracking ref is only as fresh as its last fetch, so this
# line would be a silent over-claim if it did not name that; and a gate that fetched to repair its own claim
# would move a ref every other lane in a shared checkout is reading. An unstated unknown is the whole defect
# this line exists to end, so the uncertainty is stated rather than closed the wrong way.
BRANCH="${FROZEN_SNAPSHOT_BRANCH:-origin/main}"
distance_from_branch() {
  local n
  n=$(git -C "$SRC" rev-list --count "$SHA..$BRANCH" 2>/dev/null) || {
    echo "unknown ($BRANCH does not resolve in $SRC)"; return; }
  if [ "$n" -eq 0 ]; then
    echo "AT THE TIP of $BRANCH (as of that ref's last fetch; not fetched here)"
  else
    echo "$n commit(s) behind $BRANCH (as of that ref's last fetch; not fetched here)"
  fi
}
echo "distance   $(distance_from_branch)"
# ENGINE/QJS NO LONGER HAS A REVISION OF ITS OWN. This line used to print the submodule commit the
# superproject pinned, and a reader could quote it as a revision. After the subtree merge the only thing
# `<sha>:engine/qjs` names is a TREE, which is not a revision and must not be printed where one was — so what
# is printed is the population, which is what the gate above actually checked.
echo "engine/qjs $QN entries  (subtree of $SHA; no revision of its own)"
# PRINTED BECAUSE AN INPUT NOBODY NAMES IS READ FROM WHEREVER THE RESOLVER FINDS IT. This is the one line that
# distinguishes a gate that read this snapshot's dependency tree from one that walked out to the root fallback,
# and it states the edition is the source tree's rather than the revision's — see the residual above.
echo "node_modules $NM entries  (symlink to $TOOLS/node_modules; edition is whatever is installed there)"

# A GITLINK IS TRACKED AND STILL ARRIVES EMPTY, WHICH IS THE ONE PROVISIONING CASE THE TOOLCHAIN REASONING
# ABOVE DOES NOT REACH. emsdk and node_modules are provisioned because the clone brings NOTHING that git does
# not track. A submodule is tracked -- so it reads as covered and is not: `git clone` records the gitlink and
# populates no files at all, leaving a directory with zero entries. A gate whose inputs live there then runs
# against a tree with a hole in it, and the hole is silent: an instrument that adds a file with `if (exists)`
# skips it without a word, and prints a resolved-of-total that is a fraction of a population missing its
# largest member.
#
# MEASURED, and it is why this block exists: a test262 run from a snapshot reported `corpus missing` while the
# source tree held 53715 test cases. The check that caught it is the one below -- counting entries -- which is
# the standing rule for a frozen snapshot and which nothing in this script had been performing.
#
# THE LIST IS DERIVED FROM THE REVISION AND NEVER HARDCODED. `git ls-tree` reports mode 160000 for a gitlink,
# so the set is whatever THIS SHA records; a gitlink added by a later diff is provisioned without editing this
# script, and one removed stops being looked for. That is the same reason idlgen reads the real .idl rather
# than a table of member names: a rule derived from the artifact cannot drift from it.
#
# SYMLINKED RATHER THAN COPIED, by this file's own test -- does the BUILD WRITE TO IT. A corpus is read: the
# runner opens .js files under it and produces its output elsewhere. Copying 53715 files per freeze would cost
# minutes and buy nothing, and the object directory is private precisely because the build DOES write there.
#
# THE EDITION IS STATED RATHER THAN ASSUMED, which a gitlink allows and node_modules does not: the revision
# RECORDS a commit, so the source checkout's HEAD can be compared with it exactly. A disagreement is PRINTED
# and does not refuse -- refusing would block every freeze on a tree whose submodule sits at another commit,
# and the honest report of a corpus measured at a different edition is the edition, not a failure to measure.
GITLINKS=$(git -C "$SRC" ls-tree -r "$SHA" 2>/dev/null | awk '$2 == "commit" { print $4 }')
for gl in $GITLINKS; do
  want=$(git -C "$SRC" rev-parse "$SHA:$gl" 2>/dev/null || echo "")
  have=$(git -C "$SRC/$gl" rev-parse HEAD 2>/dev/null || echo "")
  srcn=$(ls -A "$SRC/$gl" 2>/dev/null | wc -l)
  if [ "$srcn" -lt 1 ]; then
    echo "$gl 0 entries  (NOT PROVISIONED -- the source tree's own checkout is empty, so the snapshot has none"
    echo "             either; any gate reading it will report its own failure. Populate it in $SRC with"
    echo "             \`git -c submodule.\"$gl\".update=checkout submodule update --init --depth 1 $gl\`"
    echo "             run FROM THE REPOSITORY ROOT -- git reads .gitmodules only from there, so the same"
    echo "             command run inside the parent of $gl names a different submodule and answers Skipping.)"
    continue
  fi
  # A SYMLINK AT THE GITLINK PATH MANUFACTURES A FALSE DIRTY CONE, so the link is made ONE LEVEL DOWN.
  # git compares the WORKING TREE ENTRY'S TYPE against the index: a gitlink replaced by a symlink is a TYPE
  # CHANGE, so `git status --porcelain -- <cone>` answers ` T <gl>` and gate_revision announces THE COMPILED
  # CONE IS DIRTY -- on every freeze, about a corpus sitting at exactly the commit the revision records.
  # That is worse than a missing warning: a red that is wrong on every run is the one a reader learns to skip,
  # and this particular red says the number cannot be quoted against a commit, which is the whole product of
  # a freeze. MEASURED on a throwaway clone, all three shapes, one command each:
  #   uninitialized gitlink (what a plain clone leaves)  -> clean
  #   symlink AT the gitlink path                        -> ` T`
  #   real directory holding symlinked CHILDREN          -> clean, and the corpus resolves through it
  # The third is what this does. git does not look inside an uninitialized submodule directory, so the
  # children are invisible to it while an ordinary path walk reads straight through them.
  # THE CHILDREN ARE ENUMERATED, NEVER NAMED: a hand-written `test` and `harness` is a second copy of the
  # corpus's own layout and drifts the day upstream adds a directory -- the same reason the gitlink list above
  # is derived from `ls-tree` rather than written down here.
  rm -rf "$DIR/$gl"
  mkdir -p "$DIR/$gl"
  # `.git` IS EXCLUDED AND IT IS THE ONE CHILD THAT MUST BE, because linking it is WORSE than the false dirty
  # this block exists to avoid. A submodule's `.git` is a FILE holding a path RELATIVE TO THE SOURCE TREE
  # (`../../../.git/modules/<gl>`), which resolves to nothing from a snapshot -- and git, finding it, stops
  # treating the directory as an uninitialized submodule and starts treating it as an initialized one whose
  # repository is missing. MEASURED: `git status --porcelain -- engine/qjs` then answers
  # `fatal: not a git repository: engine/qjs/test262/../../../.git/modules/engine/qjs/test262`, so the gate
  # cannot ask its question at all -- an UNASKED cone rather than a dirty one, which is the state gate_revision
  # carries beside `dirty` precisely because it is not the same claim. The corpus is the CONTENT; its own
  # repository pointer is a fact about where it was checked out and never about what it contains.
  for child in "$SRC/$gl"/* "$SRC/$gl"/.[!.]*; do
    [ -e "$child" ] || continue
    case "$(basename "$child")" in .git) continue ;; esac
    ln -s "$child" "$DIR/$gl/$(basename "$child")"
  done
  n=$(ls -A "$DIR/$gl" 2>/dev/null | wc -l)
  if [ "$n" -lt 1 ]; then
    echo "REFUSING: $DIR/$gl resolves to nothing though $SRC/$gl holds $srcn entries -- this script's own" >&2
    echo "  provisioning is broken, and a gate reading it would measure an absence as a clean result." >&2
    exit 1
  fi
  if [ -n "$want" ] && [ -n "$have" ] && [ "$want" != "$have" ]; then
    echo "$gl $n entries  (children linked from $SRC/$gl; EDITION DISAGREES -- $SHA records ${want}, the checkout is at"
    echo "             ${have}. Every number a gate takes from it belongs to the checkout's edition.)"
  else
    echo "$gl $n entries  (children linked from $SRC/$gl, minus .git; at the commit $SHA records)"
  fi
done
echo "load       $(cat /proc/loadavg)"
if [ $# -eq 0 ]; then
  # PRINT THE INVOCATION THAT NEEDS NO `cd`, because the caller's own `cd` is the one path that degrades into
  # a measurement of the working tree and this script cannot gate a shell it does not own. Passing the command
  # in makes the `cd` this script's, where `set -e` gates it — measured — and the snapshot now survives between
  # two such calls, so the sequence that used to force a caller into cd'ing once is no longer a reason to.
  echo "run it     engine/frozen_snapshot.sh $SHA $LANE <command...>"
  # THE ACT THIS INVOCATION PERFORMED, AS ITS LAST LINE, BECAUSE THE TRAILING COMMAND IS OPTIONAL AND THE MODE
  # THAT DOES NO WORK EXITS ZERO. Every discriminator this tree prescribes for a log that stopped early passes
  # on this mode's log: the status agrees, the file is stable under `wc -c`, no stage is missing, and the last
  # line used to be the `run it` hint above -- which is USAGE TEXT wearing the authority of a finished run.
  # MEASURED: a reader met exactly that log, read it as a build that had produced nothing, and was one sentence
  # from reporting a tooling failure when what had happened was that the work was never passed. That is the
  # direction this project rates worst, because it accuses an INSTRUMENT rather than a reading, and the
  # prescribed response to a broken gate is a diff aimed at a script that did precisely what it was told.
  # IT IS THE LAST LINE AND IT IS SELF-SUFFICIENT, which is one requirement and not two: a reader or a tool
  # that takes only the final line must learn the act from it, so the reasoning goes ABOVE and the `act` line
  # carries no continuation. A `note` line that had to be read with it would put the discriminator one line up
  # from where a `tail -1` looks, which is the defect with an extra step rather than a smaller one.
  # ITS PRESENCE IS ALSO A COMPLETION MARKER, which is the second job the position buys: a log ending in an
  # `act` line ran to the end of one of these two modes, and a log ending in anything else was cut, killed or
  # refused. A line at the top would have named the act and said nothing about whether the run reached its end.
  # ON STDOUT, beside `load` and `run it` rather than beside the `REFUSING:` lines, because it is a statement
  # about a SUCCESSFUL act; every refusal in this script already names itself on stderr and exits non-zero.
  echo "note       no command was passed, so no gate ran and nothing was measured. The exit 0 below is this"
  echo "           script's own provisioning succeeding and is not a verdict; an empty log after the next"
  echo "           line is this mode working rather than a run that died."
  echo "act        PROVISIONED, RAN NOTHING"
  exit 0
fi
cd "$DIR"
# A run holds one build slot for as long as its command lives, so builds queue instead of contending. Lanes
# share one fewer slot than the cores; a `coord-*` lane name takes the coordinator's own slot. The lock rides
# file descriptor 9 into the command, so it is released when the last process of the run exits. A run started
# from inside another run keeps its parent's slot.
if [ -z "${FROZEN_SNAPSHOT_SLOT:-}" ]; then
  SLOTS="${APICLIENT_BUILD_SLOTS:-$(( $(nproc) > 1 ? $(nproc) - 1 : 1 ))}"
  mkdir -p "$ROOT/slots"
  case "$LANE" in
    coord-*) FROZEN_SNAPSHOT_SLOT=coord; exec 9>"$ROOT/slots/coord"
             flock -n 9 || { echo "slot       the coordinator's slot is held; waiting"; flock 9; } ;;
    # Lane runs are served first come, first served: each takes a ticket, and only the oldest live ticket may
    # take a free slot, so a newcomer never passes a waiter. A ticket whose holder died is skipped.
    *) mkdir -p "$ROOT/slots/queue"
       exec 8>"$ROOT/slots/queue/.lock"
       flock 8
       _ticket=$(( $(cat "$ROOT/slots/queue/.next" 2>/dev/null || echo 0) ))
       echo $((_ticket + 1)) > "$ROOT/slots/queue/.next"
       echo $$ > "$ROOT/slots/queue/$_ticket"
       flock -u 8
       _said=
       while [ -z "${FROZEN_SNAPSHOT_SLOT:-}" ]; do
         flock 8
         _head=
         for _t in $(ls "$ROOT/slots/queue" | sort -n); do
           if kill -0 "$(cat "$ROOT/slots/queue/$_t" 2>/dev/null || echo 0)" 2>/dev/null; then _head=$_t; break; fi
           rm -f "$ROOT/slots/queue/$_t"
         done
         if [ "$_head" = "$_ticket" ]; then
           _i=0
           while [ "$_i" -lt "$SLOTS" ]; do
             exec 9>"$ROOT/slots/$_i"
             if flock -n 9; then FROZEN_SNAPSHOT_SLOT=$_i; rm -f "$ROOT/slots/queue/$_ticket"; break; fi
             exec 9>&-
             _i=$((_i + 1))
           done
         fi
         flock -u 8
         if [ -z "${FROZEN_SNAPSHOT_SLOT:-}" ]; then
           [ -n "$_said" ] || echo "slot       all $SLOTS lane slot(s) are held; queued as ticket $_ticket"
           _said=1
           sleep 2
         fi
       done
       exec 8>&- ;;
  esac
  export FROZEN_SNAPSHOT_SLOT
  echo "slot       $FROZEN_SNAPSHOT_SLOT"
fi
# THE COMMAND'S OWN STATUS IS THIS SCRIPT'S, AND THAT IS WHY IT IS CAPTURED RATHER THAN LEFT TO `set -e`.
# A gate's non-zero exit IS its verdict, so a line printed after the command may not swallow it and may not
# be allowed to become the status either. The capture is the whole of what makes the closing line safe.
set +e
"$@"
FROZEN_SNAPSHOT_STATUS=$?
set -e
# AND THE DISTANCE IS RE-READ HERE, WHICH IS THE POINT OF THE PAIR. The line in the banner is what the gate
# was AIMED at; this one is what it MEASURED AGAINST, computed at the moment a reader is about to quote the
# verdict, and the difference between the two is exactly the commits that landed while the gate ran.
echo "distance   $(distance_from_branch)  [AT COMPLETION -- the verdict above belongs to $SHA and to nothing else]"
# THE ACT, LAST AND SELF-SUFFICIENT -- see the `act` line in the no-command arm above for why the mode a reader
# is in may not be left to inference, and why the reasoning sits above the line rather than after it. This arm's
# hazard is the mirror of that one: its log is FULL, so nothing about it invites the question, and a reader who
# never learns which mode produced a log cannot tell a provisioning that ran nothing from a gate that ran and
# said little. Naming `$*` also states WHAT was measured, which no other line here does: the banner says which
# revision the snapshot IS, and this says what was run against it.
# THE STATUS IS QUOTED AND IS NOT BECOME. `"$@"`'s own code is captured above precisely so a closing line cannot
# swallow it or turn into it, and that capture is what makes these echoes safe; carrying the number here means a
# reader holding only the final line holds the act, the command and the verdict together.
echo "note       exit $FROZEN_SNAPSHOT_STATUS is the command's own status and is this script's. Reaching the"
echo "           line below is this run completing; a log with no \`act\` line did not get here."
echo "act        PROVISIONED AND RAN: $* (exit $FROZEN_SNAPSHOT_STATUS)"
exit "$FROZEN_SNAPSHOT_STATUS"
