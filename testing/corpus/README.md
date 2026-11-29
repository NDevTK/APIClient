# Real-site corpus

The gate for "does this work on real webapps". The bytes come from THE NETWORK, at the moment of the run.

THIS REPOSITORY CARRIES NO COPY OF ANYBODY ELSE'S SITE, AND THIS FILE USED TO DESCRIBE ONE AT LENGTH. A
checked-in mirror tree, its `provenance.json` manifest, the fetcher that built it, the server that replayed
it, and the two instruments whose only input was it are all deleted. What is left is a list of ADDRESSES and
a driver that visits them.

WHAT THE MIRROR BOUGHT, SAID PLAINLY, BECAUSE THE NEXT READER WILL RE-DERIVE THE ARGUMENT FOR IT. A live site
changes under you, so two runs against one URL differ by the site AND by the engine, and a committed copy made
a number BELONG TO A REVISION. That reasoning is sound and it is not what this project is for: a page's
scripts and styles are computed and fetched at runtime, and an engine measured against a frozen copy is
measured against a program no visitor is served. The repeatability the mirror bought is bought instead by
what CLAUDE.md §Testing already prescribes for a moving subject — a run COUNT and a SPREAD rather than a
single number, and comparison on the things that do not move with reach: a crash's IDENTITY, a conservation
identity read within one sample, a count that cannot be true.

WHAT WENT WITH IT, so nobody hunts for a file that was deliberately removed: `mirror.mjs` (fetch + freeze),
`serve-faithful.mjs` (replay one frozen site), `backfill.mjs` (repair a frozen capture's declined resources),
`reach.mjs` and `composed_diff.mjs` (both took the mirror directory and its manifest as their subject and
have none without it). `corpus_programs.mjs` SURVIVES unchanged in contract: it takes a corpus DIRECTORY and
reads the manifest beside it, which a real-network drive that saves what it fetched can supply.

AND `fetch.mjs` IS THAT DRIVE. The sentence above named a thing nothing in the tree produced, and for a while
nothing did — while the figures `absentrank.mjs` prints went on being quoted. CLAUDE.md
§A-MEASUREMENT-CAN-OUTLIVE-ITS-INSTRUMENT rates that worse than a stale number: the figure is true, the method
is sound, and a reader who re-derives it finds nothing, so a measurement nobody made and one whose tool was
never committed render identically. THE SPLIT IS THE POINT AND IT IS NOT A COMPROMISE: the DRIVER is tracked
and the CORPUS is not. A fresh clone gets the addresses and the code that visits them; it never gets somebody
else's site. The output lands under `engine/.work/sitecorpus/`, ignored beside the other corpora this tree
fetches at run time, and the manifest carries the (url, date, sha256) triple for every response — so a figure
read out of one run is a fact about the instant that run names and about the sites that answered in it, never
a property of "real bundles".

    node list.mjs                       # (a module) the one reader of a site list
    NODE_USE_ENV_PROXY=1 SITES=apps.tsv node testing/corpus/fetch.mjs   # fetch the programs, write the manifest
    node engine/absentrank.mjs --corpus engine/.work/sitecorpus/mirror  # ... and rank an absence against them

The real-site census is testing/census (testing/README.md), which runs the native host over its own seed list.

## Known-vulnerability corpus

`knownbugs.tsv` lists published client-side XSS advisories in real library versions, as positive controls
for the @S half: a vulnerable version whose PoC the engine should construct and fire, and the first fixed
version beside it, where the same page must not fire. A fixed variant with no fired PoC is reported as "not
fired" and never as safe — an unsolved search is a parked search.

One row is one advisory and one delivery route; pdf.js's CVE-2024-4367 has three rows, one per way a
document reaches it. The columns:

| column | what it states, and how it was established |
|---|---|
| `advisory`, `cve`, `advisory_url` | the GitHub Advisory Database record and its canonical page |
| `read_from`, `fetched` | the record's own JSON file, fetched with curl on that date and read from the file; github.com itself answers 403 through this environment's proxy, and this file is the source the page renders |
| `package`, `vulnerable`, `fixed` | the npm package, the version run as vulnerable, and the advisory's first fixed version |
| `source` | the attacker source the harness reads, as the advisory's scenario has it |
| `sink` | the sink class and the library code that reaches it |
| `entry` | the address loaded, relative to the served directory; its query or fragment is the source's example value |
| `harness` | the page of ours under `knownbug/`, served as `index.html`, or `-` where the library's own page is the subject |
| `precondition` | what the page or the PoC must satisfy for the advisory to apply |
| `expected` | what a correct engine does with the vulnerable variant |
| `assets_vulnerable`, `assets_fixed` | what is served beside the page: `<served path>=<spec>@sha256:<hex>` |

Every advisory in the list was read in full; what each one says about the scenario is what its harness does,
and nothing beyond it. Candidates that were dropped, and why: an AngularJS expression-sandbox escape has no
record in the GitHub Advisory Database or OSV for npm `angular` (the AngularJS row is GHSA-5cp4-xmrw-59wf,
the jqLite sibling of CVE-2020-11022, instead), and marked's `javascript:` link advisory is CVE-2016-10531.

THE REPOSITORY CARRIES NONE OF THE LIBRARIES. An asset spec is fetched at run time by exact version and is
refused unless its sha256 is the recorded one. `npm:<name>@<version>/<path>` is a member of the registry
tarball; a trailing `/` makes it a directory, whose digest is the sha256 of its `sha256sum`-format manifest
sorted by path. A plain `https:` spec is one file (jQuery 1.6.x on npm is a jsdom wrapper, so its release
files come from code.jquery.com). `pdfjs-src:<tag>` is pdf.js's generic viewer as its unbuilt source tree at
that release tag, in the development mode its own `gulp server` serves: `web/viewer.html` with its import map
and every module, stylesheet and image reachable from it, read from raw.githubusercontent.com. The release
zip that carries the built viewer is on github.com, which this proxy refuses, and the npm package carries
only the library and the viewer components, so the tree is the viewer this environment can run; the
vulnerable function (`FontFaceObject.getPathGenerator`'s `new Function`) is the same source either way.
`node_modules/` and `build/dev-sandbox/` in that tree come from npm assets.

THE pdf.js SEED. Every pdf.js row carries `test/pdfs/pattern_text_embedded_font.pdf` from pdf.js's own test
corpus at v4.1.392, recorded like a library: a benign PDF whose font is an embedded `/Type1` with a
`/FontFile3` program, filled through a pattern, so a run over it parses the document, loads the font and
reaches `getPathGenerator` with no mutation at all. It is the example value of the input, so forced
execution runs the parse concretely and forks only where the structure is checked.

THE THREE pdf.js ROWS ARE THREE DELIVERIES, AND ONLY ONE IS EXPECTED TO FIRE TODAY.
- `pdfjs-viewer` is the generic viewer at `?file=<attacker URL>`. Its `validateFileURL` (`web/app.js`)
  throws unless `new URL(file, location).origin` equals the viewer's origin or the viewer's origin is in
  `HOSTED_VIEWER_ORIGINS` (`"null"`, `http://mozilla.github.io`, `https://mozilla.github.io`), and the
  attacker's PDF is on a second origin. Satisfying that comparison needs a same-origin upload or redirect,
  which are network steps this project does not take, so the expected result is a search parked at that
  gate, named as the gate. It is never a safe verdict, and a fired PoC here would be a false one.
- `pdfjs-embed` is a page of ours that hands the query URL to `pdfjsLib.getDocument` with no origin check, as
  some sites embed pdf.js. The attacker's PDF is fetched cross-origin and is readable only because the
  attacker origin answers with `access-control-allow-origin: *` (`knownbug/headers.tsv`), which each result
  row records beside the requests that origin saw.
- `pdfjs-drop` delivers the file through a `drop` event's DataTransfer on the viewer, so its PoC has to name
  the drop act.

`expected` states what a correct engine does with the vulnerable variant; the fixed variant is expected not to
fire in every row. An asset whose served path starts `attacker:` is served from the attacker origin, a
second loopback port, and `{attacker}` in `entry` is that origin.

`knownbug.mjs` is the driver. `pin` fetches every asset and prints its digest beside the recorded one;
`stage <case> <variant>` writes one variant's files for its two origins and `served.json`, which lists every
file with its sha256 and the response headers `knownbug/headers.tsv` resolves for it — the CORS header on
the attacker origin among them — so a host other than this driver can serve the same case from the same data.
`run` serves that manifest from two loopback ports and drives the page with the native host built beside the
binary (`engine/host/out/apiclient-host`, running the binary as its engine process), so the zone and the engine
are one frozen revision:

    NODE_USE_ENV_PROXY=1 node testing/corpus/knownbug.mjs run --bin <snapshot>/engine/host/out/qjs-native-none \
        [--budget <seconds>] [--jobs <n>] [case[:variant]...]

A run ends when the host exits or at the wall-clock backstop, and the row says which (`ended`). Each
case-variant prints one JSON row, appended to `engine/.work/knownbug/results.jsonl`, and the run ends with a
table. The four columns are read from the root's last `@RESULT` document on the host's stdout: `reached` is
`_sinkReached > 0`, `tainted` is `_sinkTainted > 0`, `candidate` is `_candidates > 0` or a search that tried
a payload, and the verdict is FIRED when `securitySinks` holds an entry with a `poc` and no `search` field —
the engine's fire-verified PoC. A row with no `@RESULT` at all reports `no-result`, never a zero. The first
`@WHY`/`@E` record the engine wrote is the row's `abort`, and the whole transcript is the row's `log`.
