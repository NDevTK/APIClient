# Known holes at a4cd2b52f75364d12ede325645426234209f27d2

```
file:///home/runner/work/APIClient/APIClient/testing/findings/published.mjs:28
if (!names.every((name) => name in HOLES)) throw new Error(`the rows are ${Object.keys(HOLES).join(', ')}`);
                                                 ^

Error: the rows are swagger-ui-2, swagger-ui-3, swagger-ui-oauth, grafana, scrypted, fides, yamcs, go2rtc, altair, mkdocs-material, gi-docgen, yard, dojo-1, dojo-2, docsify, graphql-playground, reveal-3, reveal-notes, hello, pym, locize, clevertap
    at file:///home/runner/work/APIClient/APIClient/testing/findings/published.mjs:28:50
    at ModuleJob.run (node:internal/modules/esm/module_job:343:25)
    at async onImport.tracePromise.__proto__ (node:internal/modules/esm/loader:681:26)
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:117:5)

Node.js v22.23.5
```
