# web-platform-tests
revision: c06736cf20c9b46b9ad43975acf4a22fbcf877aa
corpus: bf4714d
run: https://github.com/NDevTK/APIClient/actions/runs/50975567198 attempt 1

| area | runs | pass | fail | notrun | aborted | errored | s |
|---|---|---|---|---|---|---|---|
| content-security-policy | 867 | 1116 | 859 | 117 | 300 | 0 | 1402 |
| trusted-types | 234 | 1729 | 265 | 90 | 65 | 0 | 735 |

What aborted the most runs:
```
    32 [engine/host/browser/core/html/trusted_types.c:279] Trusted Types §3.7 reached a default policy whose callback must run, which a plain C call cannot do: make the sink a step machine and call trusted_types_complia
    24 [engine/host/solver/static_guard.c:311] a flow wrote the browser module static remote_location.c:g_rows+0 from remote_location_of_document+0x275 (pc 0x908855; callers proxy_member_get<js_call_c_functi
    18 [engine/host/solver/static_guard.c:311] a flow wrote the browser module static idl_args.c:g_gattr_n+0 from idl_mint_plain_getter+0x1ab (pc 0xb4599b; callers idl_define_accessor<idl_install_accessor_ex
    10 [engine/host/solver/engine.c:15909] a `javascript:` URL evaluated to a string, which HTML §7.4.2.3.2's evaluate a javascript: URL steps 10-16 turn into a new Document replacing the active one, bui
     3 [engine/host/browser/core/dom/document.c:275] engine/host/browser/core/dom/document.c:1861 asked a realm WHICH DOCUMENT it is in a realm that has none. TWO KINDS REACH HERE and this message used to name one
     2 [engine/host/browser/core/frame/navigable.c:3462] §7.3.1.3's create reached its CROSS-INSTANCE arm for a child navigable that carries §7.4.2.2's DOCUMENT RESOURCE — an `<iframe sandbox srcdoc="…">`, whose §7.1.
     1 [engine/host/solver/c_alloc.c:195] one block of 4768 bytes was asked of the allocator, from /home/runner/work/APIClient/APIClient/engine/host/out/qjs-native-none+0x12d8886, past the ceiling of 40
     1 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `text` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘foreignObjec
     1 [engine/host/browser/core/paint/svg_paint.c:469] SVG 2's `foreignObject` element is not rendered. BUILD it: §11 "Text" over core/layout's text runs, §12.3 "The ‘image’ element" over core/image, §12.4 "The ‘for
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:60003/content-security-policy/style-src/resources/blocked.css` was fetched with the module type `css`, and HTML §8.1.4.3 "C
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:60003/common/text-plain.txt` was fetched with the module type `text`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and t
     1 [engine/host/browser/core/loader/module_map.c:88] the module `http://web-platform.test:60003/common/dummy.json` was fetched with the module type `json`, and HTML §8.1.4.3 "Creating scripts"' CSS, JSON and text
     1 [engine/host/browser/core/loader/document_load.c:100] HTML §7.5.6 Loading media documents
     1 [engine/host/browser/core/html/html_form.c:2084] a form submits to a `javascript:` action while naming another navigable in `target` or `formtarget` — §4.10.22.3 step 22 chooses that navigable and §7.4.2.3.2 "
     1 [engine/host/browser/core/frame/navigation_abort.c:286] §7.3.1.6's destroy-a-child-navigable step 4 reached a child navigable whose Navigation has an ONGOING NAVIGATE EVENT, and §7.2.6.8's abort of it RUNS THE PAGE'S
```
