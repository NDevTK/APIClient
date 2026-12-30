/* What the host states of the pages it solved, folded from its records on stderr (host/src/session.rs's `hear_solver` and `keep`):
 *   found    each proven finding as it was stated last, which is with the fewest steps and the plainest text, its `attack` as the list of its steps and its `acts` as that of the person's, null without any
 *   records  each request that a path composed, by its identity as it was stated last, with the endpoints that it is of, in which `{}` is
 *            a part that the page's code computed
 *   gaps     what a page came to that is not built, once each
 *   threw    what scripts threw and nothing caught
 *   gone     why a renderer or the network process ended that was to go on
 *   solving  how many pages were given to a renderer, and `solved` how many of them came to have nothing left
 *   units    the work that the solvers standing at the end were given, in the engine's units */
"use strict";

export function solverResult() {
  const found = new Map(), records = new Map(), gaps = new Set(), threw = new Set(), gone = [];
  let solving = 0, solved = 0, units = 0;
  return {
    /* One record of the host, by its name. */
    take(name, body) {
      if (name === '@FOUND') found.set(body.identity, { ...body, units: found.get(body.identity)?.units ?? body.units });
      else if (name === '@RECORD') records.set(body.identity, body);
      else if (name === '@GAP') gaps.add(body.of ? `${body.what}: ${body.of}` : body.what);
      else if (name === '@THREW') threw.add(body.what);
      else if (name === '@SOLVERGONE' || name === '@PAGEGONE' || name === '@NETWORKGONE') gone.push(body.why);
      else if (name === '@SOLVING' && body.solved) solving++;
      else if (name === '@SOLVED') solved++;
      else if (name === '@SOLVERWORK') units += body.units;
    },
    document: () => ({ found: [...found.values()], records: [...records.values()], gaps: [...gaps], threw: [...threw], gone, solving, solved, units }),
  };
}
