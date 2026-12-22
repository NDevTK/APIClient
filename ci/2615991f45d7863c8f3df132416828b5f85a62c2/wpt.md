# web-platform-tests
revision: 2615991f45d7863c8f3df132416828b5f85a62c2
corpus: bf4714d
run: https://github.com/NDevTK/APIClient/actions/runs/51069802057 attempt 1

| area | runs | pass | fail | notrun | aborted | errored | s |
|---|---|---|---|---|---|---|---|
| content-security-policy | 867 | 2324 | 1976 | 127 | 30 | 0 | 1101 |
| trusted-types | 234 | 2856 | 492 | 90 | 7 | 0 | 199 |

What aborted the most runs:
```
     3 [engine/host/browser/core/dom/document.c:277] engine/host/browser/core/dom/document.c:1866 asked a realm WHICH DOCUMENT it is in a realm that has none. TWO KINDS REACH HERE and this message used to name one
     2 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `text` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘foreignObjec
     2 [engine/host/browser/core/html/html_form.c:2089] a form submits to a `javascript:` action while naming another navigable in `target` or `formtarget` — §4.10.22.3 step 22 chooses that navigable and §7.4.2.3.2 "
     1 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `foreignObject` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘for
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:41655/content-security-policy/style-src/resources/blocked.css` was fetched with the module type `css`, and HTML §8.1.4.3 "C
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:41655/common/text-plain.txt` was fetched with the module type `text`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and t
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:41655/common/dummy.json` was fetched with the module type `json`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and text
     1 [engine/host/browser/core/loader/document_load.c:100] HTML §7.5.6 Loading media documents
     1 [engine/host/browser/core/html/user_activation.c:580] §6.4.2's consumption reached a navigable whose ACTIVE WINDOW is a PEER instance's — the walk is deliberately NOT origin-filtered, so a cross-origin frame is IN
     1 [engine/host/browser/core/frame/window.c:171] HTML §7.2.2.1 Opening and closing windows' `stop()` step 2 is STOP LOADING this's navigable, and this engine has no entry for it. BUILD HTML §7.4.2.5 Aborting n
     1 [engine/host/browser/core/frame/remote_location.c:201] HTML §7.2.4's Location-object navigate reached through the href setter for document p1.5-14650fb0739d0383.6-14650fb0739d0383, whose Document is in ANOTHER WASM
     1 [engine/host/browser/core/frame/navigation_abort.c:286] §7.3.1.6's destroy-a-child-navigable step 4 reached a child navigable whose Navigation has an ONGOING NAVIGATE EVENT, and §7.2.6.8's abort of it RUNS THE PAGE'S
```
