// Preloaded by testing/egress_native.mjs into a row file's process and its children: every import of
// engine/zone.mjs resolves to testing/egress_native_zone.mjs, whose loadZone hands each zone's egress questions to
// the native component. The shim's own import of it is the one left as written.
"use strict";
import { register } from 'node:module';

register('data:text/javascript,' + encodeURIComponent(`
  const ZONE = new URL('../engine/zone.mjs', ${JSON.stringify(import.meta.url)}).href;
  const SHIM = new URL('./egress_native_zone.mjs', ${JSON.stringify(import.meta.url)}).href;
  export async function resolve(specifier, context, next) {
    const r = await next(specifier, context);
    if (r.url === ZONE && context.parentURL !== SHIM) return { ...r, url: SHIM };
    return r;
  }
`));
