# web-platform-tests
revision: d4352f610a349587d35ac1eafe21d1f1a3fa41d9
corpus: bf4714d
run: https://github.com/NDevTK/APIClient/actions/runs/51084800103 attempt 1

| area | runs | pass | fail | notrun | aborted | errored | s |
|---|---|---|---|---|---|---|---|
| content-security-policy | 867 | 2323 | 1977 | 127 | 30 | 0 | 1274 |

What aborted the most runs:
```
     3 [engine/host/browser/core/dom/document.c:277] engine/host/browser/core/dom/document.c:1866 asked a realm WHICH DOCUMENT it is in a realm that has none. TWO KINDS REACH HERE and this message used to name one
     2 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `text` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘foreignObjec
     1 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `foreignObject` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘for
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:36327/content-security-policy/style-src/resources/blocked.css` was fetched with the module type `css`, and HTML §8.1.4.3 "C
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:36327/common/text-plain.txt` was fetched with the module type `text`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and t
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:36327/common/dummy.json` was fetched with the module type `json`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and text
     1 [engine/host/browser/core/loader/document_load.c:100] HTML §7.5.6 Loading media documents
     1 [engine/host/browser/core/html/user_activation.c:580] §6.4.2's consumption reached a navigable whose ACTIVE WINDOW is a PEER instance's — the walk is deliberately NOT origin-filtered, so a cross-origin frame is IN
     1 [engine/host/browser/core/frame/window.c:171] HTML §7.2.2.1 Opening and closing windows' `stop()` step 2 is STOP LOADING this's navigable, and this engine has no entry for it. BUILD HTML §7.4.2.5 Aborting n
     1 [engine/host/browser/core/frame/remote_location.c:201] HTML §7.2.4's Location-object navigate reached through the href setter for document p1.5-14650fb0739d0383.6-14650fb0739d0383, whose Document is in ANOTHER WASM
```
