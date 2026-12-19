/* The shipped host's partial surface as it prints it: `@RESULTDELTA <json>` lines, each stating only what changed
 * since the last, folded in print order into the document the last partial read (host/src/result_delta.rs states
 * the format). Its whole document is the `@RESULT` line it prints once, at the session's end. */

/* A fold over an empty document. `apply` takes one delta's JSON text and throws on a delta that names an element
   or member the fold does not hold, which is a host that broke the format; `document` is the folded document. */
export function resultFold() {
  const values = new Map(), arrays = new Map(), objects = new Map();
  const held = (m, k, what) => {
    if (!m.has(k)) throw new Error(`@RESULTDELTA names ${what} ${JSON.stringify(k)}, which no earlier delta stated`);
    return m.get(k);
  };
  const into = (m, k) => { if (!m.has(k)) m.set(k, new Map()); return m.get(k); };
  return {
    apply(text) {
      const d = JSON.parse(text);
      for (const k of d.unset ?? []) {
        if (![values, arrays, objects].some((m) => m.delete(k))) held(values, k, 'the member');
      }
      for (const [k, ids] of Object.entries(d.drop ?? {})) {
        const a = held(arrays, k, 'the array');
        for (const id of ids) if (!a.delete(id)) held(a, id, `an element of ${k}:`);
      }
      for (const [k, names] of Object.entries(d.del ?? {})) {
        const o = held(objects, k, 'the object');
        for (const n of names) if (!o.delete(n)) held(o, n, `a member of ${k}:`);
      }
      for (const [k, v] of Object.entries(d.set ?? {})) values.set(k, v);
      for (const [k, els] of Object.entries(d.add ?? {})) {
        const a = into(arrays, k);
        for (const [id, e] of els) {
          if (a.has(id)) throw new Error(`@RESULTDELTA adds the id ${id} to ${k} twice`);
          a.set(id, e);
        }
      }
      for (const [k, members] of Object.entries(d.put ?? {})) {
        const o = into(objects, k);
        for (const [n, v] of Object.entries(members)) o.set(n, v);
      }
    },
    document() {
      return Object.fromEntries([...values, ...[...arrays].map(([k, a]) => [k, [...a.values()]]),
                                 ...[...objects].map(([k, o]) => [k, Object.fromEntries(o)])]);
    },
  };
}
