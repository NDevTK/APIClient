# web-platform-tests
revision: d4352f610a349587d35ac1eafe21d1f1a3fa41d9
corpus: bf4714d
run: https://github.com/NDevTK/APIClient/actions/runs/51008063033 attempt 1

| area | runs | pass | fail | notrun | aborted | errored | s |
|---|---|---|---|---|---|---|---|
| html/canvas/element | 1253 | 1418 | 1771 | 119 | 19 | 0 | 981 |
| content-security-policy | 867 | 2323 | 1978 | 127 | 30 | 0 | 1127 |
| trusted-types | 234 | 2705 | 644 | 90 | 6 | 0 | 194 |

What aborted the most runs:
```
     4 [engine/host/browser/core/dom/document.c:277] engine/host/browser/core/dom/document.c:1866 asked a realm WHICH DOCUMENT it is in a realm that has none. TWO KINDS REACH HERE and this message used to name one
     4 [engine/host/browser/core/css/css_style_declaration.c:1152] a page declares `mask-image`, a property the followed Chrome ships and this engine has not built, so the declaration is dropped as an unknown one. Build the pro
     3 [engine/host/browser/core/layout/block_flow.c:3264] <div> (display `block`): the walk of <body> (display `block`), its containing block, ended without writing where its formatting context puts it, so it is on no
     2 [engine/host/browser/core/paint/svg_paint_server.c:209] SVG 2 §14.3's pattern paint server is not built. BUILD its tile (patternUnits, patternContentUnits, viewBox) as a display list of the pattern's content repeated
     2 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `text` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘foreignObjec
     2 [engine/host/browser/core/html/html_form.c:2083] a form submits to a `javascript:` action while naming another navigable in `target` or `formtarget` — §4.10.22.3 step 22 chooses that navigable and §7.4.2.3.2 "
     2 [engine/host/browser/core/css/css_style_declaration.c:1152] a page declares `shape-outside`, a property the followed Chrome ships and this engine has not built, so the declaration is dropped as an unknown one. Build the
     2 [engine/host/browser/core/css/css_style_declaration.c:1152] a page declares `border-image-width`, a property the followed Chrome ships and this engine has not built, so the declaration is dropped as an unknown one. Build
     1 [engine/host/solver/engine.c:3643] a message was routed to a document whose every timeline has finished — keep the receiving flows live while a peer holds a WindowProxy for them
     1 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `foreignObject` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘for
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:60101/content-security-policy/style-src/resources/blocked.css` was fetched with the module type `css`, and HTML §8.1.4.3 "C
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:60101/common/text-plain.txt` was fetched with the module type `text`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and t
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:60101/common/dummy.json` was fetched with the module type `json`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and text
     1 [engine/host/browser/core/loader/document_load.c:100] HTML §7.5.6 Loading media documents
     1 [engine/host/browser/core/html/user_activation.c:580] §6.4.2's consumption reached a navigable whose ACTIVE WINDOW is a PEER instance's — the walk is deliberately NOT origin-filtered, so a cross-origin frame is IN
     1 [engine/host/browser/core/frame/window.c:171] HTML §7.2.2.1 Opening and closing windows' `stop()` step 2 is STOP LOADING this's navigable, and this engine has no entry for it. BUILD HTML §7.4.2.5 Aborting n
     1 [engine/host/browser/core/frame/remote_location.c:201] HTML §7.2.4's Location-object navigate reached through the href setter for document p1.5-14650fb0739d0383.6-14650fb0739d0383, whose Document is in ANOTHER WASM
     1 [engine/host/browser/core/frame/navigation_abort.c:286] §7.3.1.6's destroy-a-child-navigable step 4 reached a child navigable whose Navigation has an ONGOING NAVIGATE EVENT, and §7.2.6.8's abort of it RUNS THE PAGE'S
     1 [engine/host/browser/core/css/css_style_declaration.c:1152] a page declares `-webkit-box-reflect`, a property the followed Chrome ships and this engine has not built, so the declaration is dropped as an unknown one. Buil
     1 [engine/host/browser/core/css/css_presentational_hints.c:479] HTML §15.4.3 "Attributes for embedded content and images" reads an `img`'s dimension attributes off its DIMENSION ATTRIBUTE SOURCE, this `img` is a child of a `
```
