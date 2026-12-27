# Web platform tests in the browser
revision: 411bfa8431aae4aa3587c72f5ec3173599be94df
wpt: b4f5c7411b8847accedc6d6601f376444633c2cf
chrome: 159.0.8154.112
run: https://github.com/NDevTK/APIClient/actions/runs/52062061396 attempt 1

  480282/2159963 of what Chrome passes, in 44106 pages

| how a page ended | pages |
|---|---|
| OK | 31555 |
| ERROR | 6560 |
| TIMEOUT | 4911 |
| SILENT | 727 |
| CRASH | 214 |
| MEMORY | 139 |

Not run: 301 of the kind aamtest, 3045 of the kind manual, 467 of the kind print-reftest, 30454 of the kind reftest, 54062 of the kind test262, 2714 of the kind visual, 726 of the kind wdspec. Pages of which wpt.fyi has nothing of Chrome's: 0.

## Crashes

| what | pages | one of them |
|---|---|---|
| it crashed: panicked at renderer/heap/src/arena.rs:228:13: a step made more than the 268435456 bytes left to it: it has to rest sooner | 123 | /css/css-anchor-position/anchor-position-inline-001.html |
| it crashed: panicked at renderer/heap/src/mem.rs:103:5: the handle 0 of a Parser names a record of kind 0: reclaimed (0), of another kind, or of another world | 23 | /html/semantics/scripting-1/the-template-element/template-for/template-for-foster-parenting.html |
| it crashed: panicked at renderer/js/src/object.rs:511:14: a value that names a row | 11 | /html/browsers/history/the-history-interface/back-pushstate-back-history-state.html |
| it crashed: panicked at renderer/html/src/state.rs:325:42: the insertion point of the script | 6 | /custom-elements/throw-on-dynamic-markup-insertion-counter-construct.html |
| it crashed: panicked at renderer/js/src/property.rs:762:32: internal error: entered unreachable code: what a class computes is written by its class | 6 | /dom/collections/HTMLCollection-supported-property-indices.html |
| it crashed: panicked at renderer/layout/src/order.rs:577:44: index out of bounds: the len is 0 but the index is 0 | 3 | /html/rendering/replaced-elements/attributes-for-embedded-content-and-images/img-aspect-ratio.html |
| it crashed: panicked at renderer/css/src/color_space.rs:523:32: range end index 7 out of range for slice of length 3 | 2 | /css/css-backgrounds/animations/background-color-transition-colormix.html |
| it crashed: panicked at renderer/layout/src/tree.rs:1005:16: the root is one that is filled | 2 | /css/css-contain/contain-style-remove-element-crash.html |
| it crashed: panicked at renderer/web/src/custom_elements.rs:437:49: only one that is there has walks | 2 | /custom-elements/custom-element-reaction-queue.html |
| it crashed: panicked at renderer/web/src/member.rs:442:28: a built-in's number | 2 | /html/semantics/forms/the-select-element/select-add-option-crash.html |
| the network process broke the protocol: a status of 0 (the network process ended: Killed) | 2 | /fetch/h1-parsing/status-code.window.html |
| it crashed: panicked at renderer/heap/src/mem.rs:103:5: the handle 0 of a Writable names a record of kind 0: reclaimed (0), of another kind, or of another world | 2 | /streams/piping/crashtests/shutdown.html |
| the network process broke the protocol: a status of 1 (the network process ended: Killed) | 2 | /fetch/h1-parsing/h1-parsing.tentative.html?include=after-slash |
| it broke the conversation: the header "content-type" | 1 | /cors/cors-safelisted-request-header.any.html |
| it crashed: panicked at renderer/layout/src/table/mod.rs:991:17: internal error: entered unreachable code: a section has rows | 1 | /css/css-tables/table-model-fixup-2.html |
| it crashed: panicked at renderer/css/src/token.rs:81:21: internal error: entered unreachable code: a Delim token has no name | 1 | /css/css-values/attr-all-types.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/browsing-the-web/navigating-across-documents/initial-empty-document/iframe-src-204-pushState-replaceState.html that sta | 1 | /html/browsers/browsing-the-web/navigating-across-documents/initial-empty-document/iframe-src-204-pushState-replaceState.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/browsing-the-web/navigating-across-documents/navigate_too_many_calls.optional.html that stands at about:blank | 1 | /html/browsers/browsing-the-web/navigating-across-documents/navigate_too_many_calls.optional.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/history/the-location-interface/same-hash.html that stands at about:srcdoc#te%3Cst | 1 | /html/browsers/history/the-location-interface/same-hash.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/semantics/embedded-content/the-iframe-element/iframe-loading-lazy-history-pushState.html that stands at about:blank#push | 1 | /html/semantics/embedded-content/the-iframe-element/iframe-loading-lazy-history-pushState.html |
| it crashed: panicked at renderer/web/src/custom_elements.rs:779:49: the parser asked it | 1 | /html/syntax/parsing/crashtests/adoption-agency-001.html |
| it crashed: panicked at renderer/dom/src/name.rs:135:46: a name written with its parts | 1 | /html/syntax/parsing/html5lib_url.html?file=foreign-fragment |
| it broke the conversation: a page of http://web-platform.test:8000/navigation-api/navigate-event/potentially-reset-focus-no-document-element-crash.html that stands at about:srcdoc | 1 | /navigation-api/navigate-event/potentially-reset-focus-no-document-element-crash.html |
| it crashed: panicked at renderer/web/src/stylesheet.rs:354:54: so many rules are there | 1 | /css/cssom/insertRule-namespace-after-import.html |
| it crashed: panicked at renderer/web/src/custom_elements.rs:454:49: a reaction is of its element's registry | 1 | /custom-elements/registries/initial-about-blank.window.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/browsing-the-web/navigating-across-documents/initial-empty-document/initial-empty-document-pushState.html that stands a | 1 | /html/browsers/browsing-the-web/navigating-across-documents/initial-empty-document/initial-empty-document-pushState.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/semantics/embedded-content/the-iframe-element/iframe-loading-lazy-history-replaceState.html that stands at about:blank#replace | 1 | /html/semantics/embedded-content/the-iframe-element/iframe-loading-lazy-history-replaceState.html |
| it crashed: panicked at renderer/js/src/property.rs:1150:18: internal error: entered unreachable code: Computed has the attributes its class gives it | 1 | /webidl/ecmascript-binding/legacy-platform-object/DefineOwnProperty.html |
| it crashed: panicked at renderer/web/src/fetch.rs:388:32: a text is wanted, and no unknown and nothing that is still to be converted | 1 | /beacon/beacon-basic.https.window.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/history/the-history-interface/history_pushstate_url_rewriting.html that stands at blob:http://web-platform.test:8000/8f | 1 | /html/browsers/history/the-history-interface/history_pushstate_url_rewriting.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/history/the-location-interface/no-browsing-context.window.html that stands at about:blank#test | 1 | /html/browsers/history/the-location-interface/no-browsing-context.window.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/infrastructure/urls/terminology-0/nontraditional-about-srcdoc.html that stands at about:srcdoc#foo | 1 | /html/infrastructure/urls/terminology-0/nontraditional-about-srcdoc.html |
| it broke the conversation: a page of http://web-platform.test:8000/navigation-timing/not-fetched-documents.html that stands at about:srcdoc#updated | 1 | /navigation-timing/not-fetched-documents.html |
| it crashed: panicked at renderer/css/src/rule_text.rs:158:37: range start index 1 out of range for slice of length 0 | 1 | /css/css-mixins/functions/at-function-cssom.html |
| the network process ended (the network process ended: Terminated(6)) | 1 | /fetch/api/crashtests/huge-fetch.any.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/browsing-the-web/navigating-across-documents/initial-empty-document/iframe-src-204-fragment.html that stands at about:b | 1 | /html/browsers/browsing-the-web/navigating-across-documents/initial-empty-document/iframe-src-204-fragment.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/history/the-location-interface/location-hash-about-blank.html that stands at about:blank#baz | 1 | /html/browsers/history/the-location-interface/location-hash-about-blank.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/browsers/history/the-location-interface/location_hash.html# that stands at about:srcdoc#test | 1 | /html/browsers/history/the-location-interface/location_hash.html |
| it broke the conversation: a page of http://web-platform.test:8000/html/rendering/non-replaced-elements/the-frameset-and-frame-elements/frame-no-frameset-crash.html that stands at about:blank | 1 | /html/rendering/non-replaced-elements/the-frameset-and-frame-elements/frame-no-frameset-crash.html |
| it broke the conversation: a page of http://web-platform.test:8000/navigation-api/currententrychange-event/navigate-from-initial-about-blank-same-doc.html that stands at about:blank#1 | 1 | /navigation-api/currententrychange-event/navigate-from-initial-about-blank-same-doc.html |
| it crashed: panicked at renderer/css/src/numeric.rs:192:48: a power of ten was asked for | 1 | /svg/types/scripted/SVGAngle-valueAsString.html |

## Pages that left the machine little memory

- /wasm/core/gc/array_copy.wast.js.html: its processes held 4133 MB, and the machine had 1876 MB left
- /wasm/core/multi-memory/align0.wast.js.html: its processes held 3045 MB, and the machine had 1799 MB left
- /wasm/core/memory_size.wast.js.html: its processes held 3515 MB, and the machine had 1782 MB left
- /wasm/core/multi-memory/float_memory0.wast.js.html: its processes held 3151 MB, and the machine had 1777 MB left
- /wasm/core/multi-memory/data_drop0.wast.js.html: its processes held 3419 MB, and the machine had 2007 MB left
- /wasm/core/multi-memory/imports3.wast.js.html: its processes held 3714 MB, and the machine had 1573 MB left
- /wasm/core/multi-memory/load2.wast.js.html: its processes held 2462 MB, and the machine had 2056 MB left
- /wasm/core/multi-memory/memory_fill0.wast.js.html: its processes held 3205 MB, and the machine had 1875 MB left
- /wasm/core/multi-memory/memory_size1.wast.js.html: its processes held 3618 MB, and the machine had 1858 MB left
- /wasm/core/multi-memory/memory_trap0.wast.js.html: its processes held 3159 MB, and the machine had 2026 MB left
- /wasm/core/multi-memory/store1.wast.js.html: its processes held 3496 MB, and the machine had 1774 MB left
- /wasm/core/nop.wast.js.html: its processes held 3836 MB, and the machine had 1826 MB left
- /wasm/core/ref_func.wast.js.html: its processes held 3805 MB, and the machine had 1723 MB left
- /wasm/core/relaxed-simd/i32x4_relaxed_trunc.wast.js.html: its processes held 3248 MB, and the machine had 2042 MB left
- /wasm/core/relaxed-simd/relaxed_madd_nmadd.wast.js.html: its processes held 3226 MB, and the machine had 1558 MB left
- /wasm/core/return_call_indirect.wast.js.html: its processes held 3334 MB, and the machine had 2010 MB left
- /wasm/core/simd/simd_const.wast.js.html: its processes held 3353 MB, and the machine had 1534 MB left
- /wasm/core/simd/simd_f32x4_cmp.wast.js.html: its processes held 3801 MB, and the machine had 1831 MB left
- /wasm/core/simd/simd_i16x8_arith.wast.js.html: its processes held 3454 MB, and the machine had 1563 MB left
- /wasm/core/simd/simd_i16x8_extmul_i8x16.wast.js.html: its processes held 3348 MB, and the machine had 1609 MB left
- /wasm/core/simd/simd_i32x4_arith2.wast.js.html: its processes held 3176 MB, and the machine had 2022 MB left
- /wasm/core/simd/simd_i32x4_extmul_i16x8.wast.js.html: its processes held 4083 MB, and the machine had 1685 MB left
- /wasm/core/simd/simd_i64x2_arith2.wast.js.html: its processes held 2984 MB, and the machine had 2038 MB left
- /wasm/core/simd/simd_i8x16_arith2.wast.js.html: its processes held 3722 MB, and the machine had 1871 MB left
- /wasm/core/simd/simd_load32_lane.wast.js.html: its processes held 3438 MB, and the machine had 1694 MB left
- /wasm/core/simd/simd_lane.wast.js.html: its processes held 3651 MB, and the machine had 1707 MB left
- /wasm/core/simd/simd_load_splat.wast.js.html: its processes held 3952 MB, and the machine had 1874 MB left
- /wasm/core/simd/simd_store64_lane.wast.js.html: its processes held 3419 MB, and the machine had 1905 MB left
- /wasm/core/simd/simd_splat.wast.js.html: its processes held 3539 MB, and the machine had 1958 MB left
- /wasm/core/start.wast.js.html: its processes held 3195 MB, and the machine had 1958 MB left
- /wasm/core/token.wast.js.html: its processes held 3509 MB, and the machine had 1871 MB left
- /wasm/core/elem.wast.js.html: its processes held 3472 MB, and the machine had 1781 MB left
- /wasm/core/f32.wast.js.html: its processes held 3943 MB, and the machine had 1670 MB left
- /wasm/core/func.wast.js.html: its processes held 3170 MB, and the machine had 1883 MB left
- /wasm/core/gc/ref_test.wast.js.html: its processes held 3513 MB, and the machine had 1530 MB left
- /wasm/core/i32.wast.js.html: its processes held 4015 MB, and the machine had 1899 MB left
- /wasm/core/gc/extern.wast.js.html: its processes held 3732 MB, and the machine had 1912 MB left
- /wasm/core/imports.wast.js.html: its processes held 3835 MB, and the machine had 1681 MB left
- /wasm/core/local_tee.wast.js.html: its processes held 3768 MB, and the machine had 1731 MB left
- /wasm/core/load.wast.js.html: its processes held 3512 MB, and the machine had 1800 MB left
- /wasm/core/memory64/endianness64.wast.js.html: its processes held 3903 MB, and the machine had 1868 MB left
- /wasm/core/memory64/memory64.wast.js.html: its processes held 3978 MB, and the machine had 2012 MB left
- /wasm/core/memory64/table_size64.wast.js.html: its processes held 3332 MB, and the machine had 1798 MB left
- /wasm/core/memory_trap.wast.js.html: its processes held 3842 MB, and the machine had 1705 MB left
- /wasm/core/multi-memory/binary0.wast.js.html: its processes held 3662 MB, and the machine had 1732 MB left
- /wasm/core/multi-memory/exports0.wast.js.html: its processes held 3039 MB, and the machine had 1890 MB left
- /wasm/core/multi-memory/imports0.wast.js.html: its processes held 2987 MB, and the machine had 1735 MB left
- /wasm/core/multi-memory/imports4.wast.js.html: its processes held 3092 MB, and the machine had 1621 MB left
- /wasm/core/multi-memory/linking3.wast.js.html: its processes held 3066 MB, and the machine had 1874 MB left
- /wasm/core/multi-memory/memory_grow.wast.js.html: its processes held 3448 MB, and the machine had 1681 MB left
- /wasm/core/multi-memory/memory_trap1.wast.js.html: its processes held 2860 MB, and the machine had 1844 MB left
- /wasm/core/multi-memory/memory_size2.wast.js.html: its processes held 3957 MB, and the machine had 1609 MB left
- /wasm/core/obsolete-keywords.wast.js.html: its processes held 3779 MB, and the machine had 1800 MB left
- /wasm/core/multi-memory/store2.wast.js.html: its processes held 3023 MB, and the machine had 1705 MB left
- /wasm/core/relaxed-simd/relaxed_min_max.wast.js.html: its processes held 3070 MB, and the machine had 1630 MB left
- /wasm/core/return_call_ref.wast.js.html: its processes held 3267 MB, and the machine had 1703 MB left
- /wasm/core/simd/simd_conversions.wast.js.html: its processes held 2983 MB, and the machine had 2054 MB left
- /wasm/core/simd/simd_bit_shift.wast.js.html: its processes held 3741 MB, and the machine had 1873 MB left
- /wasm/core/simd/simd_f32x4_pmin_pmax.wast.js.html: its processes held 3401 MB, and the machine had 1931 MB left
- /wasm/core/simd/simd_f64x2_cmp.wast.js.html: its processes held 3247 MB, and the machine had 2074 MB left
- /wasm/core/simd/simd_i16x8_arith2.wast.js.html: its processes held 3863 MB, and the machine had 1608 MB left
- /wasm/core/simd/simd_i16x8_q15mulr_sat_s.wast.js.html: its processes held 3409 MB, and the machine had 1711 MB left
- /wasm/core/simd/simd_i32x4_cmp.wast.js.html: its processes held 3736 MB, and the machine had 1845 MB left
- /wasm/core/simd/simd_i32x4_trunc_sat_f32x4.wast.js.html: its processes held 2757 MB, and the machine had 1603 MB left
- /wasm/core/simd/simd_i64x2_cmp.wast.js.html: its processes held 3893 MB, and the machine had 1809 MB left
- /wasm/core/simd/simd_linking.wast.js.html: its processes held 3549 MB, and the machine had 1996 MB left
- /wasm/core/simd/simd_load64_lane.wast.js.html: its processes held 3125 MB, and the machine had 1845 MB left
- /wasm/core/simd/simd_load_zero.wast.js.html: its processes held 2873 MB, and the machine had 1891 MB left
- /wasm/core/simd/simd_store8_lane.wast.js.html: its processes held 3739 MB, and the machine had 1811 MB left
- /wasm/core/store.wast.js.html: its processes held 3093 MB, and the machine had 1846 MB left
- /wasm/core/table_grow.wast.js.html: its processes held 3783 MB, and the machine had 1880 MB left
- /wasm/proposals/custom-descriptors/core/custom-descriptors/br_on_cast_desc_eq_fail.wast.js.tentative.html: its processes held 3371 MB, and the machine had 1898 MB left
- /wasm/core/func_ptrs.wast.js.html: its processes held 3727 MB, and the machine had 2317 MB left
- /wasm/core/gc/binary-gc.wast.js.html: its processes held 4107 MB, and the machine had 1612 MB left
- /wasm/core/gc/struct.wast.js.html: its processes held 4009 MB, and the machine had 2049 MB left
- /wasm/core/inline-module.wast.js.html: its processes held 4087 MB, and the machine had 2009 MB left
- /wasm/core/memory64/float_memory64.wast.js.html: its processes held 4117 MB, and the machine had 1691 MB left
- /wasm/core/multi-memory/float_exprs0.wast.js.html: its processes held 4106 MB, and the machine had 1817 MB left
- /wasm/core/multi-memory/load0.wast.js.html: its processes held 3455 MB, and the machine had 1490 MB left
- /wasm/core/multi-memory/memory_init0.wast.js.html: its processes held 2734 MB, and the machine had 1570 MB left
- /wasm/core/multi-memory/memory_copy0.wast.js.html: its processes held 3265 MB, and the machine had 1631 MB left
- /wasm/core/multi-memory/memory_size3.wast.js.html: its processes held 3377 MB, and the machine had 1933 MB left
- /wasm/core/multi-memory/start0.wast.js.html: its processes held 3647 MB, and the machine had 1538 MB left
- /wasm/core/multi-memory/traps0.wast.js.html: its processes held 4003 MB, and the machine had 1824 MB left
- /wasm/core/ref.wast.js.html: its processes held 3317 MB, and the machine had 1774 MB left
- /wasm/core/ref_null.wast.js.html: its processes held 3130 MB, and the machine had 1681 MB left
- /wasm/core/relaxed-simd/relaxed_dot_product.wast.js.html: its processes held 3124 MB, and the machine had 2083 MB left
- /wasm/core/return.wast.js.html: its processes held 3355 MB, and the machine had 1952 MB left
- /wasm/core/simd/simd_bitwise.wast.js.html: its processes held 3182 MB, and the machine had 1972 MB left
- /wasm/core/select.wast.js.html: its processes held 3446 MB, and the machine had 1816 MB left
- /wasm/core/simd/simd_f32x4.wast.js.html: its processes held 3064 MB, and the machine had 1924 MB left
- /wasm/core/simd/simd_f32x4_rounding.wast.js.html: its processes held 3450 MB, and the machine had 1612 MB left
- /wasm/core/simd/simd_f64x2_pmin_pmax.wast.js.html: its processes held 4086 MB, and the machine had 1676 MB left
- /wasm/core/simd/simd_i16x8_cmp.wast.js.html: its processes held 3462 MB, and the machine had 1710 MB left
- /wasm/core/simd/simd_i16x8_sat_arith.wast.js.html: its processes held 3222 MB, and the machine had 1810 MB left
- /wasm/core/simd/simd_i32x4_dot_i16x8.wast.js.html: its processes held 3678 MB, and the machine had 1637 MB left
- /wasm/core/simd/simd_i32x4_trunc_sat_f64x2.wast.js.html: its processes held 3513 MB, and the machine had 1992 MB left
- /wasm/core/simd/simd_i64x2_extmul_i32x4.wast.js.html: its processes held 3615 MB, and the machine had 1556 MB left
- /wasm/core/simd/simd_i8x16_sat_arith.wast.js.html: its processes held 3660 MB, and the machine had 1854 MB left
- /wasm/core/simd/simd_load.wast.js.html: its processes held 3642 MB, and the machine had 1503 MB left
- /wasm/core/simd/simd_load8_lane.wast.js.html: its processes held 3200 MB, and the machine had 1895 MB left
- /wasm/core/simd/simd_memory-multi.wast.js.html: its processes held 3652 MB, and the machine had 1627 MB left
- /wasm/core/simd/simd_store16_lane.wast.js.html: its processes held 3342 MB, and the machine had 1969 MB left
- /wasm/core/skip-stack-guard-page.wast.js.html: its processes held 3789 MB, and the machine had 1665 MB left
- /wasm/core/switch.wast.js.html: its processes held 3123 MB, and the machine had 1914 MB left
- /wasm/core/table_set.wast.js.html: its processes held 4042 MB, and the machine had 1379 MB left
- /wasm/core/unreachable.wast.js.html: its processes held 3864 MB, and the machine had 1520 MB left
- /wasm/proposals/custom-descriptors/core/custom-descriptors/array_new_exact.wast.js.tentative.html: its processes held 3666 MB, and the machine had 1661 MB left
- /wasm/core/multi-memory/address1.wast.js.html: its processes held 3891 MB, and the machine had 1817 MB left
- /wasm/core/multi-memory/float_exprs1.wast.js.html: its processes held 3957 MB, and the machine had 1800 MB left
- /wasm/core/multi-memory/linking1.wast.js.html: its processes held 4024 MB, and the machine had 1790 MB left
- /wasm/core/multi-memory/load1.wast.js.html: its processes held 4109 MB, and the machine had 1896 MB left
- /wasm/core/multi-memory/memory_copy1.wast.js.html: its processes held 3851 MB, and the machine had 2002 MB left
- /wasm/core/multi-memory/memory_size_import.wast.js.html: its processes held 3775 MB, and the machine had 1950 MB left
- /wasm/core/multi-memory/store0.wast.js.html: its processes held 3350 MB, and the machine had 1660 MB left
- /wasm/core/names.wast.js.html: its processes held 3484 MB, and the machine had 1692 MB left
- /wasm/core/ref_as_non_null.wast.js.html: its processes held 3497 MB, and the machine had 1812 MB left
- /wasm/core/relaxed-simd/i16x8_relaxed_q15mulr_s.wast.js.html: its processes held 3652 MB, and the machine had 1937 MB left
- /wasm/core/relaxed-simd/relaxed_laneselect.wast.js.html: its processes held 3804 MB, and the machine had 1488 MB left
- /wasm/core/return_call.wast.js.html: its processes held 3753 MB, and the machine had 1603 MB left
- /wasm/core/simd/simd_address.wast.js.html: its processes held 3460 MB, and the machine had 1449 MB left
- /wasm/core/simd/simd_boolean.wast.js.html: its processes held 3458 MB, and the machine had 1636 MB left
- /wasm/core/simd/simd_f32x4_arith.wast.js.html: its processes held 3432 MB, and the machine had 1776 MB left
- /wasm/core/simd/simd_f64x2.wast.js.html: its processes held 3308 MB, and the machine had 1863 MB left
- /wasm/core/simd/simd_f64x2_rounding.wast.js.html: its processes held 3285 MB, and the machine had 1807 MB left
- /wasm/core/simd/simd_i16x8_extadd_pairwise_i8x16.wast.js.html: its processes held 3723 MB, and the machine had 1718 MB left
- /wasm/core/simd/simd_i32x4_arith.wast.js.html: its processes held 3680 MB, and the machine had 1389 MB left
- /wasm/core/simd/simd_i32x4_extadd_pairwise_i16x8.wast.js.html: its processes held 3301 MB, and the machine had 1983 MB left
- /wasm/core/simd/simd_i64x2_arith.wast.js.html: its processes held 3363 MB, and the machine had 1748 MB left
- /wasm/core/simd/simd_i8x16_arith.wast.js.html: its processes held 3856 MB, and the machine had 1748 MB left
- /wasm/core/simd/simd_int_to_int_extend.wast.js.html: its processes held 3110 MB, and the machine had 1667 MB left
- /wasm/core/simd/simd_load16_lane.wast.js.html: its processes held 3528 MB, and the machine had 1484 MB left
- /wasm/core/simd/simd_select.wast.js.html: its processes held 3157 MB, and the machine had 1777 MB left
- /wasm/core/simd/simd_load_extend.wast.js.html: its processes held 3608 MB, and the machine had 1965 MB left
- /wasm/core/simd/simd_store32_lane.wast.js.html: its processes held 3547 MB, and the machine had 1555 MB left
- /wasm/core/stack.wast.js.html: its processes held 3358 MB, and the machine had 2063 MB left
- /wasm/core/table.wast.js.html: its processes held 3379 MB, and the machine had 1550 MB left
- /wasm/core/table_size.wast.js.html: its processes held 3579 MB, and the machine had 1727 MB left
- /wasm/proposals/custom-descriptors/core/custom-descriptors/exact-casts.wast.js.tentative.html: its processes held 3528 MB, and the machine had 1931 MB left

## By area, the most missing first

| area | pages | we pass | Chrome passes | share |
|---|---|---|---|---|
| encoding | 1347 | 4059 | 1152195 | 0.4% |
| wasm | 567 | 10 | 192987 | 0.0% |
| editing | 897 | 3674 | 108707 | 3.4% |
| WebCryptoAPI | 340 | 19491 | 56012 | 34.8% |
| webnn | 625 | 252 | 14185 | 1.8% |
| css/css-typed-om | 411 | 67 | 12526 | 0.5% |
| fetch | 961 | 3579 | 12527 | 28.6% |
| svg | 906 | 7363 | 15386 | 47.9% |
| html/semantics | 2861 | 14710 | 21668 | 67.9% |
| dom | 897 | 60957 | 66849 | 91.2% |
| referrer-policy | 1482 | 3203 | 8475 | 37.8% |
| shadow-dom | 422 | 9803 | 14430 | 67.9% |
| webcodecs | 377 | 9 | 4400 | 0.2% |
| IndexedDB | 831 | 1542 | 5922 | 26.0% |
| html/canvas | 3589 | 1951 | 6279 | 31.1% |
| webgl | 30 | 7 | 4282 | 0.2% |
| streams | 322 | 1334 | 5539 | 24.1% |
| css/css-anchor-position | 320 | 9511 | 13707 | 69.4% |
| css/css-grid | 833 | 10728 | 14534 | 73.8% |
| sanitizer-api | 53 | 77 | 3761 | 2.0% |
| css/css-values | 327 | 6361 | 10020 | 63.5% |
| trusted-types | 253 | 68 | 3691 | 1.8% |
| url | 79 | 8857 | 12451 | 71.1% |
| domparsing | 105 | 391 | 3732 | 10.5% |
| mathml | 350 | 1665 | 4694 | 35.5% |
| urlpattern | 32 | 6 | 3034 | 0.2% |
| service-workers | 341 | 243 | 3061 | 7.9% |
| input-events | 35 | 76 | 2504 | 3.0% |
| content-security-policy | 985 | 1831 | 4153 | 44.1% |
| websockets | 1036 | 21 | 2158 | 1.0% |
| webrtc | 272 | 23 | 2136 | 1.1% |
| html/browsers | 849 | 870 | 2878 | 30.2% |
| html/dom | 276 | 68873 | 70709 | 97.4% |
| pointerevents | 264 | 900 | 2580 | 34.9% |
| workers | 353 | 26 | 1506 | 1.7% |
| css/css-text | 433 | 3791 | 5212 | 72.7% |
| css/css-align | 265 | 3923 | 5314 | 73.8% |
| webtransport | 155 | 4 | 1343 | 0.3% |
| html/webappapis | 378 | 2333 | 3604 | 64.7% |
| css/css-flexbox | 423 | 3656 | 4919 | 74.3% |
| html/rendering | 194 | 10088 | 11221 | 89.9% |
| css/css-properties-values-api | 120 | 152 | 1274 | 11.9% |
| resource-timing | 178 | 32 | 1133 | 2.8% |
| xhr | 447 | 1204 | 2302 | 52.3% |
| webxr | 184 | 147 | 1229 | 12.0% |
| mixed-content | 389 | 1088 | 2165 | 50.3% |
| fs | 103 | 5 | 1038 | 0.5% |
| compression | 78 | 4 | 1020 | 0.4% |
| custom-elements | 237 | 3844 | 4840 | 79.4% |
| cookies | 89 | 264 | 1253 | 21.1% |
| html/infrastructure | 160 | 621 | 1567 | 39.6% |
| FileAPI | 117 | 798 | 1640 | 48.7% |
| touch-events | 18 | 122 | 951 | 12.8% |
| html-aam | 37 | 0 | 783 | 0.0% |
| scroll-animations | 271 | 1394 | 2172 | 64.2% |
| css/css-gaps | 98 | 3410 | 4178 | 81.6% |
| mimesniff | 7 | 774 | 1511 | 51.2% |
| css/motion | 51 | 4236 | 4954 | 85.5% |
| mediacapture-record | 120 | 2 | 704 | 0.3% |
| selection | 220 | 33832 | 34526 | 98.0% |
| webusb | 49 | 37 | 701 | 5.3% |
| html/cross-origin-opener-policy | 164 | 1 | 651 | 0.2% |
| css/css-fonts | 191 | 7762 | 8407 | 92.3% |
| media-source | 98 | 11 | 620 | 1.8% |
| webaudio | 371 | 5192 | 5789 | 89.7% |
| css/css-shapes | 154 | 6923 | 7515 | 92.1% |
| css/cssom-view | 248 | 1761 | 2348 | 75.0% |
| css/css-sizing | 275 | 5827 | 6384 | 91.3% |
| preload | 91 | 385 | 939 | 41.0% |
| css/css-borders | 174 | 3915 | 4459 | 87.8% |
| server-timing | 10 | 1 | 540 | 0.2% |
| css/selectors | 523 | 4848 | 5373 | 90.2% |
| speculation-rules | 554 | 29 | 552 | 5.3% |
| css/mediaqueries | 39 | 1185 | 1685 | 70.3% |
| wai-aria | 38 | 110 | 609 | 18.1% |
| upgrade-insecure-requests | 196 | 345 | 841 | 41.0% |
| accname | 22 | 0 | 494 | 0.0% |
| css/geometry | 32 | 1079 | 1569 | 68.8% |
| html/interaction | 211 | 235 | 725 | 32.4% |
| html/syntax | 420 | 8511 | 8975 | 94.8% |
| css/css-conditional | 314 | 2864 | 3288 | 87.1% |
| storage | 59 | 61 | 476 | 12.8% |
| css/cssom | 298 | 3949 | 4359 | 90.6% |
| css/css-view-transitions | 227 | 1088 | 1489 | 73.1% |
| cookiestore | 76 | 212 | 603 | 35.2% |
| web-locks | 91 | 122 | 513 | 23.8% |
| html/cross-origin-embedder-policy | 114 | 99 | 481 | 20.6% |
| webidl | 63 | 413 | 786 | 52.5% |
| css/css-masking | 84 | 4391 | 4762 | 92.2% |
| mediacapture-streams | 62 | 80 | 448 | 17.9% |
| webauthn | 56 | 69 | 434 | 15.9% |
| css/css-overflow | 299 | 849 | 1193 | 71.2% |
| css/css-mixins | 71 | 155 | 485 | 32.0% |
| css/css-cascade | 122 | 1430 | 1756 | 81.4% |
| encrypted-media | 100 | 27 | 351 | 7.7% |
| css/css-scroll-snap | 208 | 534 | 851 | 62.7% |
| web-animations | 193 | 3851 | 4154 | 92.7% |
| css/css-color | 77 | 11679 | 11973 | 97.5% |
| media-capabilities | 12 | 22 | 315 | 7.0% |
| webrtc-stats | 11 | 2 | 293 | 0.7% |
| subresource-integrity | 41 | 219 | 508 | 43.1% |
| scheduler | 118 | 59 | 343 | 17.2% |
| navigation-api | 541 | 326 | 602 | 54.2% |
| connection-allowlist | 97 | 110 | 358 | 30.7% |
| push-api | 18 | 19 | 267 | 7.1% |
| html/document-isolation-policy | 62 | 35 | 280 | 12.5% |
| performance-timeline | 76 | 97 | 340 | 28.5% |
| css/css-pseudo | 94 | 583 | 821 | 71.0% |
| html/editing | 256 | 606 | 840 | 72.1% |
| user-timing | 61 | 629 | 861 | 73.1% |
| css/css-display | 52 | 370 | 596 | 62.1% |
| notifications | 31 | 85 | 307 | 27.7% |
| css/css-transforms | 142 | 5340 | 5548 | 96.3% |
| clipboard-apis | 62 | 36 | 241 | 14.9% |
| background-fetch | 16 | 9 | 211 | 4.3% |
| css/css-contain | 194 | 393 | 584 | 67.3% |
| uievents | 77 | 271 | 459 | 59.0% |
| compute-pressure | 45 | 1 | 186 | 0.5% |
| webvtt | 75 | 11 | 193 | 5.7% |
| payment-request | 33 | 5 | 183 | 2.7% |
| infrastructure | 139 | 71 | 247 | 28.7% |
| cors | 27 | 289 | 463 | 62.4% |
| css/css-highlight-api | 30 | 55 | 225 | 24.4% |
| screen-capture | 16 | 19 | 187 | 10.2% |
| webrtc-encoded-transform | 43 | 23 | 186 | 12.4% |
| event-timing | 78 | 17 | 174 | 9.8% |
| eventsource | 111 | 0 | 153 | 0.0% |
| css/css-writing-modes | 107 | 263 | 415 | 63.4% |
| css/filter-effects | 64 | 3210 | 3361 | 95.5% |
| x-frame-options | 7 | 11 | 160 | 6.9% |
| file-system-access | 14 | 16 | 164 | 9.8% |
| scroll-to-text-fragment | 38 | 11 | 159 | 6.9% |
| accelerometer | 12 | 5 | 152 | 3.3% |
| webmessaging | 174 | 162 | 308 | 52.6% |
| html/the-xhtml-syntax | 13 | 25462 | 25607 | 99.4% |
| css/css-inline | 68 | 563 | 706 | 79.7% |
| worklets | 22 | 0 | 142 | 0.0% |
| client-hints | 132 | 57 | 198 | 28.8% |
| webhid | 6 | 22 | 160 | 13.8% |
| long-animation-frame | 58 | 0 | 134 | 0.0% |
| speech-api | 18 | 132 | 266 | 49.6% |
| navigation-timing | 62 | 331 | 464 | 71.3% |
| fedcm | 82 | 1 | 131 | 0.8% |
| css/css-break | 172 | 765 | 894 | 85.6% |
| intersection-observer | 170 | 295 | 421 | 70.1% |
| storage-access-api | 42 | 8 | 133 | 6.0% |
| permissions-policy | 125 | 34 | 158 | 21.5% |
| soft-navigation-heuristics | 97 | 1 | 122 | 0.8% |
| digital-credentials | 35 | 2 | 121 | 1.7% |
| fullscreen | 99 | 112 | 230 | 48.7% |
| permissions | 19 | 80 | 197 | 40.6% |
| serial | 9 | 21 | 138 | 15.2% |
| layout-instability | 83 | 2 | 117 | 1.7% |
| css/css-syntax | 53 | 414 | 528 | 78.4% |
| css/css-counter-styles | 20 | 272 | 385 | 70.6% |
| hr-time | 23 | 42 | 154 | 27.3% |
| credential-management | 16 | 32 | 143 | 22.4% |
| css/css-animations | 187 | 1357 | 1468 | 92.4% |
| mediacapture-image | 24 | 55 | 164 | 33.5% |
| largest-contentful-paint | 76 | 6 | 112 | 5.4% |
| orientation-sensor | 16 | 4 | 109 | 3.7% |
| picture-in-picture | 18 | 0 | 104 | 0.0% |
| css/css-multicol | 263 | 1677 | 1779 | 94.3% |
| css/css-ui | 124 | 2272 | 2374 | 95.7% |
| css/css-viewport | 44 | 710 | 810 | 87.7% |
| geolocation | 24 | 28 | 127 | 22.0% |
| presentation-api | 13 | 16 | 115 | 13.9% |
| web-based-payment-handler | 13 | 12 | 109 | 11.0% |
| css/css-transitions | 150 | 3021 | 3113 | 97.0% |
| idle-detection | 12 | 1 | 93 | 1.1% |
| html/user-activation | 72 | 0 | 87 | 0.0% |
| css/css-tables | 193 | 941 | 1026 | 91.7% |
| reporting | 34 | 9 | 94 | 9.6% |
| css/css-position | 157 | 1547 | 1631 | 94.8% |
| css/css-images | 55 | 3514 | 3597 | 97.7% |
| close-watcher | 70 | 18 | 100 | 18.0% |
| gpc | 7 | 19 | 101 | 18.8% |
| webrtc-extensions | 14 | 0 | 82 | 0.0% |
| css/css-page | 34 | 80 | 159 | 50.3% |
| webmidi | 1 | 12 | 87 | 13.8% |
| secure-contexts | 13 | 1 | 72 | 1.4% |
| css/css-variables | 69 | 449 | 518 | 86.7% |
| inert | 30 | 44 | 113 | 38.9% |
| console | 19 | 39 | 107 | 36.4% |
| longtask-timing | 22 | 1 | 69 | 1.4% |
| paint-timing | 61 | 4 | 71 | 5.6% |
| webrtc-svc | 5 | 0 | 67 | 0.0% |
| css/css-logical | 86 | 1300 | 1365 | 95.2% |
| secure-payment-confirmation | 20 | 3 | 68 | 4.4% |
| css/css-scroll-anchoring | 82 | 34 | 98 | 34.7% |
| webstorage | 57 | 1235 | 1297 | 95.2% |
| encoding-detection | 75 | 0 | 61 | 0.0% |
| css/css-shadow | 106 | 312 | 372 | 83.9% |
| device-bound-session-credentials | 34 | 0 | 60 | 0.0% |
| css/css-backgrounds | 75 | 3211 | 3269 | 98.2% |
| loading | 53 | 0 | 56 | 0.0% |
| html/anonymous-iframe | 32 | 2 | 57 | 3.5% |
| screen-wake-lock | 19 | 13 | 67 | 19.4% |
| signed-exchange | 60 | 4 | 57 | 7.0% |
| web-extensions | 7 | 0 | 53 | 0.0% |
| magnetometer | 10 | 4 | 56 | 7.1% |
| gyroscope | 10 | 3 | 54 | 5.6% |
| beacon | 17 | 50 | 99 | 50.5% |
| css/css-color-hdr | 7 | 110 | 159 | 69.2% |
| svg-aam | 7 | 0 | 49 | 0.0% |
| payment-method-manifest | 11 | 0 | 48 | 0.0% |
| element-timing | 53 | 3 | 50 | 6.0% |
| focus | 41 | 8 | 55 | 14.5% |
| quirks | 22 | 6950 | 6997 | 99.3% |
| ua-client-hints | 4 | 47 | 94 | 50.0% |
| acid | 1 | 53 | 100 | 53.0% |
| ambient-light | 10 | 3 | 49 | 6.1% |
| clear-site-data | 15 | 4 | 49 | 8.2% |
| generic-sensor | 3 | 2 | 46 | 4.3% |
| gamepad | 5 | 41 | 84 | 48.8% |
| web-bundle | 29 | 1 | 40 | 2.5% |
| dpub-aam | 1 | 0 | 39 | 0.0% |
| document-picture-in-picture | 22 | 1 | 39 | 2.6% |
| orientation-event | 29 | 103 | 141 | 73.0% |
| css/css-nesting | 32 | 102 | 139 | 73.4% |
| css/css-lists | 55 | 656 | 692 | 94.8% |
| ai | 200 | 2 | 37 | 5.4% |
| js-self-profiling | 28 | 2 | 37 | 5.4% |
| mediacapture-fromelement | 12 | 23 | 58 | 39.7% |
| netinfo | 3 | 39 | 74 | 52.7% |
| remote-playback | 9 | 12 | 47 | 25.5% |
| compat | 14 | 104 | 136 | 76.5% |
| import-maps | 59 | 364 | 396 | 91.9% |
| mediacapture-extensions | 13 | 0 | 32 | 0.0% |
| periodic-background-sync | 3 | 10 | 42 | 23.8% |
| resize-observer | 38 | 99 | 131 | 75.6% |
| css/css-text-decor | 57 | 1337 | 1368 | 97.7% |
| font-access | 12 | 0 | 31 | 0.0% |
| media-playback-quality | 1 | 0 | 30 | 0.0% |
| badging | 8 | 17 | 46 | 37.0% |
| imagebitmap-renderingcontext | 15 | 0 | 29 | 0.0% |
| old-tests | 15 | 10 | 38 | 26.3% |
| virtual-keyboard | 3 | 15 | 43 | 34.9% |
| pointerlock | 21 | 43 | 70 | 61.4% |
| background-sync | 3 | 9 | 35 | 25.7% |
| css/css-font-loading | 33 | 188 | 214 | 87.9% |
| css/CSS2 | 111 | 2582 | 2607 | 99.0% |
| is-input-pending | 12 | 13 | 38 | 34.2% |
| video-rvfc | 8 | 12 | 37 | 32.4% |
| content-index | 5 | 7 | 31 | 22.6% |
| css/css-box | 53 | 946 | 970 | 97.5% |
| mediacapture-insertable-streams | 20 | 0 | 22 | 0.0% |
| css/css-content | 18 | 251 | 272 | 92.3% |
| css/css-ruby | 43 | 89 | 109 | 81.7% |
| device-memory | 4 | 20 | 40 | 50.0% |
| css/css-overscroll-behavior | 12 | 82 | 101 | 81.2% |
| domxpath | 37 | 1145 | 1164 | 98.4% |
| web-install | 5 | 0 | 19 | 0.0% |
| css/css-color-adjust | 17 | 148 | 166 | 89.2% |
| mst-content-hint | 4 | 5 | 23 | 21.7% |
| battery-status | 17 | 42 | 59 | 71.2% |
| device-posture | 5 | 14 | 31 | 45.2% |
| forced-colors-mode | 18 | 2 | 19 | 10.5% |
| html/capability-delegation | 7 | 0 | 17 | 0.0% |
| css/css-scrollbars | 27 | 69 | 85 | 81.2% |
| jpegxl | 14 | 3 | 19 | 15.8% |
| delegated-ink | 5 | 0 | 14 | 0.0% |
| page-visibility | 11 | 27 | 41 | 65.9% |
| vibration | 4 | 13 | 26 | 50.0% |
| input-device-capabilities | 3 | 10 | 22 | 45.5% |
| measure-memory | 16 | 4 | 15 | 26.7% |
| screen-orientation | 15 | 27 | 38 | 71.1% |
| css/fill-stroke | 10 | 195 | 205 | 95.1% |
| network-error-logging | 12 | 0 | 10 | 0.0% |
| animation-worklet | 24 | 9 | 18 | 50.0% |
| eyedropper | 2 | 2 | 11 | 18.2% |
| html/obsolete | 18 | 48 | 57 | 84.2% |
| timing-entrytypes-registry | 3 | 3 | 12 | 25.0% |
| trust-tokens | 3 | 7 | 15 | 46.7% |
| visual-viewport | 21 | 28 | 36 | 77.8% |
| captured-mouse-events | 4 | 2 | 9 | 22.2% |
| web-otp | 1 | 6 | 13 | 46.2% |
| core-aam | 1 | 0 | 7 | 0.0% |
| webrtc-priority | 2 | 0 | 7 | 0.0% |
| density-size-correction | 2 | 0 | 6 | 0.0% |
| requestidlecallback | 21 | 51 | 57 | 89.5% |
| shape-detection | 28 | 2 | 8 | 25.0% |
| window-management | 7 | 0 | 6 | 0.0% |
| mediacapture-region | 1 | 0 | 6 | 0.0% |
| audio-output | 10 | 15 | 20 | 75.0% |
| css/css-env | 13 | 59 | 64 | 92.2% |
| css/css-paint-api | 4 | 21 | 26 | 80.8% |
| mediasession | 9 | 119 | 124 | 96.0% |
| screen-details | 3 | 2 | 7 | 28.6% |
| savedata | 2 | 5 | 10 | 50.0% |
| css/css-easing | 15 | 146 | 150 | 97.3% |
| entries-api | 6 | 22 | 26 | 84.6% |
| keyboard-map | 8 | 21 | 25 | 84.0% |
| permissions-request | 2 | 4 | 8 | 50.0% |
| installedapp | 2 | 14 | 18 | 77.8% |
| permissions-revoke | 2 | 4 | 8 | 50.0% |
| css/fetching | 1 | 0 | 4 | 0.0% |
| graphics-aria | 1 | 0 | 3 | 0.0% |
| js | 35 | 112 | 115 | 97.4% |
| keyboard-lock | 7 | 33 | 36 | 91.7% |
| viewport-segments | 3 | 0 | 3 | 0.0% |
| xml | 34 | 67 | 70 | 95.7% |
| html/meta | 1 | 0 | 3 | 0.0% |
| managed | 2 | 0 | 3 | 0.0% |
| mediacapture-handle | 1 | 2 | 5 | 40.0% |
| contenteditable | 5 | 5 | 7 | 71.4% |
| css/css-navigation | 24 | 37 | 39 | 94.9% |
| payment-method-basic-card | 4 | 0 | 2 | 0.0% |
| contacts | 1 | 0 | 2 | 0.0% |
| deprecation-reporting | 2 | 2 | 4 | 50.0% |
| intervention-reporting | 2 | 2 | 4 | 50.0% |
| nav-tracking-mitigations | 2 | 0 | 2 | 0.0% |
| accessibility | 60 | 59 | 60 | 98.3% |
| direct-sockets | 5 | 0 | 1 | 0.0% |
| fenced-frame | 9 | 5 | 6 | 83.3% |
| https-upgrades | 6 | 0 | 1 | 0.0% |
| webrtc-identity | 4 | 21 | 22 | 95.5% |
| apng | 1 | 0 | 1 | 0.0% |
| content-dpr | 1 | 0 | 1 | 0.0% |
| viewport | 1 | 0 | 1 | 0.0% |
| audio-session | 3 | 14 | 14 | 100.0% |
| autoplay-policy-detection | 3 | 14 | 14 | 100.0% |
| bluetooth | 158 | 24 | 24 | 100.0% |
| container-timing | 55 | 0 | 0 | - |
| css/compositing | 21 | 168 | 168 | 100.0% |
| css/css-device-adapt | 7 | 5 | 5 | 100.0% |
| css/css-exclusions | 8 | 0 | 0 | - |
| css/css-forced-color-adjust | 4 | 14 | 14 | 100.0% |
| css/css-forms | 10 | 56 | 56 | 100.0% |
| css/css-layout-api | 19 | 15 | 15 | 100.0% |
| css/css-link-params | 9 | 19 | 19 | 100.0% |
| css/css-parser-api | 1 | 5 | 5 | 100.0% |
| css/css-rhythm | 17 | 69 | 69 | 100.0% |
| css/css-size-adjust | 5 | 215 | 215 | 100.0% |
| css/css-will-change | 6 | 174 | 174 | 100.0% |
| css/css-zoom | 1 | 1 | 1 | 100.0% |
| cssom | 2 | 2 | 2 | 100.0% |
| document-policy | 10 | 3 | 3 | 100.0% |
| geolocation-sensor | 1 | 1 | 1 | 100.0% |
| html-media-capture | 2 | 14 | 14 | 100.0% |
| html/links | 7 | 5 | 5 | 100.0% |
| merchant-validation | 4 | 1 | 1 | 100.0% |
| page-lifecycle | 5 | 19 | 19 | 100.0% |
| png | 4 | 4 | 4 | 100.0% |
| proximity | 4 | 3 | 3 | 100.0% |
| subapps | 8 | 11 | 11 | 100.0% |
| web-monetization | 2 | 3 | 3 | 100.0% |
| web-nfc | 11 | 3 | 3 | 100.0% |
| web-share | 15 | 16 | 16 | 100.0% |
| webmcp | 124 | 25 | 25 | 100.0% |
| webdriver | 1 | 14 | 14 | 100.0% |
| print | 1 | 0 | 0 | - |
| webrtc-ice | 1 | 0 | 0 | - |
| cpu-performance | 1 | 1 | 1 | 100.0% |
| ecmascript | 2 | 21 | 21 | 100.0% |
| hsts | 1 | 0 | 0 | - |
| payment-method-id | 1 | 0 | 0 | - |
| private-click-measurement | 1 | 15 | 15 | 100.0% |
| scroll-performance-timing | 1 | 0 | 0 | - |
| css/css-image-animation | 1 | 0 | 0 | - |
| css/css-motion-path | 1 | 1 | 1 | 100.0% |
