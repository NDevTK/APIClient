/* The row sets of the census objects the result document carries, read from the engine's own declarations: the
 * METRIC lines of solver/metrics/*.def for a census composed through the registry, and the composer's format
 * string for one composed by hand. engine/stages.mjs's census readers take both kinds of row from here, so a row
 * the engine writes is never named in a list beside it. */

/* A hand-composed census's rows: every `\"name\":%…` in the composer's format string between `from` and the first
   `to` after it, split by conversion (`%s` splices a nested composer's object, every other conversion is a number).
   Names are matched as raw bytes, never decoded, so a key that needed an escape is not found and the composer then
   names nothing, which throws. `label` names the composer in a refusal and `why` is the caller's reason. */
export function composerFields(src, from, to, label, why) {
  const open = src.indexOf(from);
  if (open < 0)
    throw new Error(`[census-rows] cannot find ${JSON.stringify(from)} in ${label} — ${why}, and the row set is ` +
                    `taken from that composer rather than from a list beside it; a renamed or moved composer ` +
                    `is a change to state, not one to guess a remembered list past.`);
  const close = src.indexOf(to, open);
  if (close < 0)
    throw new Error(`[census-rows] the composer at ${JSON.stringify(from)} in ${label} does not reach ` +
                    `${JSON.stringify(to)} — ${why}. An unterminated region yields a short row set.`);
  const body = src.slice(open, close).replace(/\/\*[\s\S]*?\*\//g, " ").replace(/^[ \t]*\/\/.*$/gm, " ");
  const numeric = [], object = [];
  for (const m of body.matchAll(/\\"([A-Za-z_][A-Za-z0-9_]*)\\":%([-0-9.]*)([a-zA-Z]+)/g)) {
    const into = m[3] === "s" ? object : numeric;
    if (!numeric.includes(m[1]) && !object.includes(m[1])) into.push(m[1]);
  }
  if (!numeric.length && !object.length)
    throw new Error(`[census-rows] the composer at ${JSON.stringify(from)} in ${label} names no field at all — ` +
                    `${why}. A composer with none is one whose shape this reader no longer recognises.`);
  return { numeric, object };
}

/* A registry census's rows: the METRIC lines of each family's declaration file, in emission order, split by
   representation (OBJECT is a nested composer's object, every other one a number). Every `METRIC(` is one row of
   the full grammar or a throw, so a row this reader cannot parse is never dropped. `defs` is [{label, src}]. */
export function defFields(defs, why) {
  const numeric = [], object = [];
  for (const { label, src } of defs) {
    const code = src.replace(/\/\*[\s\S]*?\*\//g, " ");
    const opens = (code.match(/\bMETRIC\s*\(/g) || []).length;
    let rows = 0;
    for (const m of code.matchAll(/\bMETRIC\(\s*\w+\s*,\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*,\s*[A-Z]+\s*,\s*"[^"]*"\s*,\s*[A-Z]+\s*,\s*"[^"]*"\s*,\s*([A-Z0-9]+)\s*\)/g)) {
      rows++;
      if (numeric.includes(m[1]) || object.includes(m[1]))
        throw new Error(`[census-rows] ${label} declares \`${m[1]}\` a second time in one census — ${why}.`);
      (m[2] === "OBJECT" ? object : numeric).push(m[1]);
    }
    if (!rows || rows !== opens)
      throw new Error(`[census-rows] ${label} holds ${opens} METRIC( row(s) and ${rows} parse — ${why}, and a ` +
                      `row this reader cannot read would leave the row set short.`);
  }
  return { numeric, object };
}
