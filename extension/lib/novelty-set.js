// lib/novelty-set.js — the product's known identities, per agent-cluster origin, and what each engine instance
// is still owed of them.
//
// engine/host/solver/novelty.h defines an emission's identity and is its only speller: every result document
// carries `_novelty.identities`, one `<kind> <32 hex>` line per identity that instance emitted (a counted kind,
// a drive of uncalled code, adds ` <count>`, that instance's own drives of it), and this file keeps their union
// per spelling the engine stated. The spelling is every identity's first digested field, so two spellings' sets
// are disjoint and the product, their union, only grows. An instance is handed each set of its partition at boot
// and incrementally (`NoveltyLearn`), refuses whole those its build does not speak, pays a credit only for an
// identity absent from the rest, and lowers a drive's optimism by the count.
//
// The partition is the origin this zone stamped on the emitting cluster, never anything the engine wrote: an
// engine runs the attacker's bundle, so a set it could write into another origin's partition would let one page
// zero the reward of another's discoveries; the engine's scope keeps two sites' relative addresses apart. Loaded
// by extension/bridge.js and, verbatim, by engine/trusted.mjs and engine/noveltygate.mjs.

/* partition origin -> spelling -> { lines: [line…] in arrival order, plain: Set of the uncounted lines,
   counts: Map from a counted line's `<kind> <hex>` to the product's total } */
const _noveltyParts = new Map();
/* The product's size: every uncounted identity across the partitions and their spellings, the count Level 1's
   discount is keyed on (extension/bridge.js's level1At). A counted line is a drive of uncalled code, which is
   optimism and not value. */
function noveltyProductSize() {
  let n = 0;
  for (const sets of _noveltyParts.values())
    for (const p of sets.values()) n += p.plain.size;
  return n;
}
/* The set of `partition` under `spelling`, made empty on first ask. */
function noveltySet(partition, spelling) {
  let sets = _noveltyParts.get(partition);
  if (sets === undefined) _noveltyParts.set(partition, sets = new Map());
  let p = sets.get(spelling);
  if (p === undefined) sets.set(spelling, p = { lines: [], plain: new Set(), counts: new Map() });
  return p;
}
/* Sets whose lines grew since noveltyTakeDirty last ran, for the persistence edge: partition -> Set of spellings. */
const _noveltyDirty = new Map();
function noveltyMarkDirty(partition, spelling) {
  if (!_noveltyDirty.has(partition)) _noveltyDirty.set(partition, new Set());
  _noveltyDirty.get(partition).add(spelling);
}

/* Folds one result document's `_novelty` into `partition`; answers `{added, refused}`: how many lines were new,
   and each line refused with its reason. `counted` is the emitting instance's own record (a Map, `<kind> <hex>`
   -> the count it last reported), because a result is re-composed whole on every partial: a counted line adds
   what the instance's count rose by since its last result, so one drive is counted once however many results
   repeat it. A result under another spelling is folded into that spelling's set; no set is ever dropped. The
   record is the engine's statement and so input: a record that
   is not {spelling, identities[]} is refused whole, and a line that is not an identity, or a count below that
   instance's last, is refused alone; a refusal changes nothing. */
function noveltyAbsorb(partition, nov, counted) {
  DCHECK(typeof partition === "string", "a novelty partition is not an origin string: " + String(partition));
  /* Asked by shape and not by `instanceof`: engine/trusted.mjs loads this file into a realm of its own and
     hands it a Map of its realm. */
  DCHECK(!!counted && typeof counted.has === "function" && typeof counted.set === "function",
         "a novelty absorb was handed no per-instance count record");
  if (!nov || typeof nov !== "object" || typeof nov.spelling !== "string" || nov.spelling === "" ||
      nov.spelling.indexOf("\n") >= 0 || !Array.isArray(nov.identities))
    return { added: 0, refused: [{ line: JSON.stringify(nov === undefined ? null : nov).slice(0, 200),
                                   reason: "not a `_novelty` record {spelling, identities[]}" }] };
  const p = noveltySet(partition, nov.spelling);
  let added = 0;
  const refused = [];
  for (const line of nov.identities) {
    const m = typeof line === "string" ? /^([a-z]+ [0-9a-f]{32})(?: ([1-9][0-9]*))?$/.exec(line) : null;
    if (m === null) {
      refused.push({ line: String(line), reason: "not `<kind> <32 hex>[ <count>]`" });
      continue;
    }
    if (m[2] === undefined) {
      if (p.plain.has(line)) continue;
      p.plain.add(line);
      p.lines.push(line);
      added++;
      continue;
    }
    const key = m[1], n = Number(m[2]);
    const last = counted.has(key) ? counted.get(key) : 0;
    if (n < last) {
      refused.push({ line, reason: "a count below the " + last + " this instance reported before" });
      continue;
    }
    if (n === last) continue;
    counted.set(key, n);
    const total = (p.counts.has(key) ? p.counts.get(key) : 0) + (n - last);
    p.counts.set(key, total);
    p.lines.push(key + " " + total);
    added++;
  }
  if (added) noveltyMarkDirty(partition, nov.spelling);
  return { added, refused };
}

/* What an instance has not yet been handed of `partition`, as solver/novelty.h's set texts, one per spelling
   with lines it is owed, in no particular order; empty when it is owed nothing. `handed` is the instance's own
   record, a Map from spelling to the lines of that set it was handed, empty before its first handover; it is
   advanced here, in the same turn the caller sends the texts, so no line can be absorbed between the read and
   the record. `counted` is the same instance's absorb record: a counted identity is handed once, at the set's
   current total less what that instance reported, because the engine adds its own drives to what it is handed,
   and an identity left at zero is not handed. Every line of that identity since the last handover is superseded
   by the total, and a line older than the instance's own latest report can hold less than it. */
function noveltyOwed(partition, handed, counted) {
  DCHECK(!!handed && typeof handed.get === "function" && typeof handed.set === "function",
         "an instance's novelty handover record is not a Map from spelling to lines handed");
  DCHECK(!!counted && typeof counted.has === "function" && typeof counted.get === "function",
         "a novelty handover was given no per-instance count record");
  const sets = _noveltyParts.get(partition);
  const texts = [];
  if (sets === undefined) return texts;
  for (const [spelling, p] of sets) {
    const from = handed.has(spelling) ? handed.get(spelling) : 0;
    DCHECK(Number.isInteger(from) && from >= 0 && from <= p.lines.length,
           "an instance was handed more novelty lines than its partition's set holds");
    if (from === p.lines.length) continue;
    handed.set(spelling, p.lines.length);
    texts.push(noveltyText(spelling, p, from, counted));
  }
  return texts;
}
/* Lines [from, end) of set `p` as one set text. */
function noveltyText(spelling, p, from, counted) {
  let text = spelling + "\n";
  const told = new Set();
  for (let i = from; i < p.lines.length; i++) {
    const line = p.lines[i];
    if (p.plain.has(line)) { text += line + "\n"; continue; }
    const key = line.slice(0, line.lastIndexOf(" "));
    if (told.has(key)) continue;
    told.add(key);
    const others = p.counts.get(key) - (counted.has(key) ? counted.get(key) : 0);
    DCHECK(others >= 0,
           "an instance's own count of " + key + " exceeds its partition's total, which is the sum of every " +
           "reporter's latest count including this one's");
    if (others > 0) text += key + " " + others + "\n";
  }
  return text;
}

/* The sets that grew, as `{partition, spelling, lines}` records for the persistence edge, each counted identity
   once at its current total, and forgets that they grew. A record is keyed by its partition and spelling. */
function noveltyTakeDirty() {
  const out = [];
  for (const [partition, spellings] of _noveltyDirty)
    for (const spelling of spellings) {
      const p = _noveltyParts.get(partition).get(spelling);
      const lines = [...p.plain];
      for (const [key, total] of p.counts) lines.push(key + " " + total);
      out.push({ partition, spelling, lines });
    }
  _noveltyDirty.clear();
  return out;
}

/* One persisted record back into the set, at the zone's start. The record is this zone's own write, and a
   record keyed by its partition alone (an older zone's) may stand beside a later one of the same set, so the
   fold is idempotent: plain lines join the set, and a counted line's total, which only climbs, is the larger. */
function noveltyRestore(rec) {
  DCHECK(!!rec && typeof rec.partition === "string" && typeof rec.spelling === "string" && rec.spelling !== "" &&
         Array.isArray(rec.lines), "a persisted novelty record is not {partition, spelling, lines}");
  const p = noveltySet(rec.partition, rec.spelling);
  for (const line of rec.lines) {
    const m = typeof line === "string" ? /^([a-z]+ [0-9a-f]{32})(?: ([1-9][0-9]*))?$/.exec(line) : null;
    DCHECK(m !== null, "a persisted novelty record holds a line that is not an identity (" + String(line) +
                       ") — the record is this zone's own write of lines it accepted");
    if (m[2] === undefined) {
      if (!p.plain.has(line)) { p.plain.add(line); p.lines.push(line); }
      continue;
    }
    const n = Number(m[2]);
    if (p.counts.has(m[1]) && p.counts.get(m[1]) >= n) continue;
    p.counts.set(m[1], n);
    p.lines.push(m[1] + " " + n);
  }
}

/* Every partition gone: the Clear button's contract. */
function noveltyClear() {
  _noveltyParts.clear();
  _noveltyDirty.clear();
}
