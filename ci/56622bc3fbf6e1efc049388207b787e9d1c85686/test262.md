# test262
revision: 56622bc3fbf6e1efc049388207b787e9d1c85686
corpus: 07dbcbca04c5ac73eefd752eb0a67a893c159374
run: https://github.com/NDevTK/APIClient/actions/runs/51314665128 attempt 1

no total: part(s) 3 6 of 9 printed no summary; the others had 2 errors in 64668 executions

## part 0 of 9
```
==================== test262 (feature) ====================
  0/9261 errors, 0 leaks   (errors = spec-wrong under time-travel; bisect vs d0c2272)
  NOT RUN: 4784 excluded by test262.conf, 560 skipped for a feature — the count above is over what remained
    …NONE for an unlisted feature: every one matches a deliberate =skip in test262.conf [features], each of which names the capability whose arrival retires it —
      canonical-tz, decorators, import-defer, Intl-enumeration, intl-normative-optional, Intl.DateTimeFormat-datetimestyle
      Intl.DateTimeFormat-dayPeriod, Intl.DateTimeFormat-extend-timezonename, Intl.DateTimeFormat-formatRange, Intl.DateTimeFormat-fractionalSecondDigits, Intl.DisplayNames-v2, Intl.DisplayNames
      Intl.DurationFormat, Intl.Era-monthcode, Intl.ListFormat, Intl.Locale-info, Intl.Locale, Intl.NumberFormat-unified
      Intl.NumberFormat-v3, Intl.RelativeTimeFormat, Intl.Segmenter, source-phase-imports-module-source, source-phase-imports, Temporal
  mode=all — each collected file executed BOTH sloppy and strict unless flagged noStrict/onlyStrict/module/raw, so the count above is EXECUTIONS, not files
  cpu: 160.30 s consumed of the 900s budget
  feature: 100.0% engaged (201573022/201573022 back-edges), 0 nested-gap
  drive-to-completion: 0  (no bytecode body was entered by C recursion under a flow — says NOTHING about C-to-C
                          recursion, which only engine/recgate.mjs measures)
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 1 of 9
```
==================== test262 (feature) ====================
  2/9262 errors, 0 leaks   (errors = spec-wrong under time-travel; bisect vs d0c2272)
  FAILING:
    test262/test/built-ins/Array/prototype/toLocaleString/invoke-element-tolocalestring.js:26: unexpected error: Test262Error: Actual [undefined, undefined] and expected [] should have the same contents. must invoke element toLocaleString with no arguments when provided no arguments
    test262/test/built-ins/Array/prototype/toLocaleString/invoke-element-tolocalestring.js:26: strict mode: unexpected error: Test262Error: Actual [undefined, undefined] and expected [] should have the same contents. must invoke element toLocaleString with no arguments when provided no arguments
  NOT RUN: 4785 excluded by test262.conf, 561 skipped for a feature — the count above is over what remained
    …NONE for an unlisted feature: every one matches a deliberate =skip in test262.conf [features], each of which names the capability whose arrival retires it —
      canonical-tz, decorators, import-defer, Intl-enumeration, intl-normative-optional, Intl.DateTimeFormat-datetimestyle
      Intl.DateTimeFormat-dayPeriod, Intl.DateTimeFormat-extend-timezonename, Intl.DateTimeFormat-formatRange, Intl.DateTimeFormat-fractionalSecondDigits, Intl.DisplayNames-v2, Intl.DisplayNames
      Intl.DurationFormat, Intl.Era-monthcode, Intl.ListFormat, Intl.Locale-info, Intl.Locale, Intl.NumberFormat-unified
      Intl.NumberFormat-v3, Intl.RelativeTimeFormat, Intl.Segmenter, source-phase-imports-module-source, source-phase-imports, Temporal
  mode=all — each collected file executed BOTH sloppy and strict unless flagged noStrict/onlyStrict/module/raw, so the count above is EXECUTIONS, not files
  cpu: 116.18 s consumed of the 900s budget
  feature: 100.0% engaged (179106965/179106965 back-edges), 0 nested-gap
  drive-to-completion: 0  (no bytecode body was entered by C recursion under a flow — says NOTHING about C-to-C
                          recursion, which only engine/recgate.mjs measures)
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 2 of 9
```
==================== test262 (feature) ====================
  0/9257 errors, 0 leaks   (errors = spec-wrong under time-travel; bisect vs d0c2272)
  NOT RUN: 4784 excluded by test262.conf, 564 skipped for a feature — the count above is over what remained
    …NONE for an unlisted feature: every one matches a deliberate =skip in test262.conf [features], each of which names the capability whose arrival retires it —
      canonical-tz, decorators, import-defer, Intl-enumeration, intl-normative-optional, Intl.DateTimeFormat-datetimestyle
      Intl.DateTimeFormat-dayPeriod, Intl.DateTimeFormat-extend-timezonename, Intl.DateTimeFormat-formatRange, Intl.DateTimeFormat-fractionalSecondDigits, Intl.DisplayNames-v2, Intl.DisplayNames
      Intl.DurationFormat, Intl.Era-monthcode, Intl.ListFormat, Intl.Locale-info, Intl.Locale, Intl.NumberFormat-unified
      Intl.NumberFormat-v3, Intl.RelativeTimeFormat, Intl.Segmenter, source-phase-imports-module-source, source-phase-imports, Temporal
  mode=all — each collected file executed BOTH sloppy and strict unless flagged noStrict/onlyStrict/module/raw, so the count above is EXECUTIONS, not files
  cpu: 97.87 s consumed of the 900s budget
  feature: 100.0% engaged (162864797/162864797 back-edges), 0 nested-gap
  drive-to-completion: 0  (no bytecode body was entered by C recursion under a flow — says NOTHING about C-to-C
                          recursion, which only engine/recgate.mjs measures)
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 3 of 9
```
==================== test262 (feature) ====================
  DID-NOT-COMPLETE — killed by the 900s CPU budget — 900.0 s of real CPU consumed, not elapsed, so the corpus genuinely needs more than this
---- last 60 lines of captured output ----
[running] test262/test/language/expressions/call/tco-non-eval-function-dynamic.js

---- child signal=SIGXCPU status=null ----
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 4 of 9
```
==================== test262 (feature) ====================
  0/9193 errors, 0 leaks   (errors = spec-wrong under time-travel; bisect vs d0c2272)
  NOT RUN: 4784 excluded by test262.conf, 582 skipped for a feature — the count above is over what remained
    …NONE for an unlisted feature: every one matches a deliberate =skip in test262.conf [features], each of which names the capability whose arrival retires it —
      canonical-tz, decorators, import-defer, Intl-enumeration, intl-normative-optional, Intl.DateTimeFormat-datetimestyle
      Intl.DateTimeFormat-dayPeriod, Intl.DateTimeFormat-extend-timezonename, Intl.DateTimeFormat-formatRange, Intl.DateTimeFormat-fractionalSecondDigits, Intl.DisplayNames-v2, Intl.DisplayNames
      Intl.DurationFormat, Intl.Era-monthcode, Intl.ListFormat, Intl.Locale-info, Intl.Locale, Intl.NumberFormat-unified
      Intl.NumberFormat-v3, Intl.RelativeTimeFormat, Intl.Segmenter, source-phase-imports-module-source, source-phase-imports, Temporal
  mode=all — each collected file executed BOTH sloppy and strict unless flagged noStrict/onlyStrict/module/raw, so the count above is EXECUTIONS, not files
  cpu: 127.07 s consumed of the 900s budget
  feature: 100.0% engaged (134217525/134217525 back-edges), 0 nested-gap
  drive-to-completion: 0  (no bytecode body was entered by C recursion under a flow — says NOTHING about C-to-C
                          recursion, which only engine/recgate.mjs measures)
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 5 of 9
```
==================== test262 (feature) ====================
  0/9190 errors, 0 leaks   (errors = spec-wrong under time-travel; bisect vs d0c2272)
  NOT RUN: 4784 excluded by test262.conf, 585 skipped for a feature — the count above is over what remained
    …NONE for an unlisted feature: every one matches a deliberate =skip in test262.conf [features], each of which names the capability whose arrival retires it —
      canonical-tz, decorators, import-defer, Intl-enumeration, intl-normative-optional, Intl.DateTimeFormat-datetimestyle
      Intl.DateTimeFormat-dayPeriod, Intl.DateTimeFormat-extend-timezonename, Intl.DateTimeFormat-formatRange, Intl.DateTimeFormat-fractionalSecondDigits, Intl.DisplayNames-v2, Intl.DisplayNames
      Intl.DurationFormat, Intl.Era-monthcode, Intl.ListFormat, Intl.Locale-info, Intl.Locale, Intl.NumberFormat-unified
      Intl.NumberFormat-v3, Intl.RelativeTimeFormat, Intl.Segmenter, source-phase-imports-module-source, source-phase-imports, Temporal
  mode=all — each collected file executed BOTH sloppy and strict unless flagged noStrict/onlyStrict/module/raw, so the count above is EXECUTIONS, not files
  cpu: 125.09 s consumed of the 900s budget
  feature: 100.0% engaged (132608370/132608370 back-edges), 0 nested-gap
  drive-to-completion: 0  (no bytecode body was entered by C recursion under a flow — says NOTHING about C-to-C
                          recursion, which only engine/recgate.mjs measures)
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 6 of 9
```
==================== test262 (feature) ====================
  DID-NOT-COMPLETE — killed by the 900s CPU budget — 899.9 s of real CPU consumed, not elapsed, so the corpus genuinely needs more than this
---- last 60 lines of captured output ----
[running] test262/test/language/expressions/call/tco-non-eval-with.js

---- child signal=SIGXCPU status=null ----
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 7 of 9
```
==================== test262 (feature) ====================
  0/9260 errors, 0 leaks   (errors = spec-wrong under time-travel; bisect vs d0c2272)
  NOT RUN: 4784 excluded by test262.conf, 565 skipped for a feature — the count above is over what remained
    …NONE for an unlisted feature: every one matches a deliberate =skip in test262.conf [features], each of which names the capability whose arrival retires it —
      canonical-tz, decorators, import-defer, Intl-enumeration, intl-normative-optional, Intl.DateTimeFormat-datetimestyle
      Intl.DateTimeFormat-dayPeriod, Intl.DateTimeFormat-extend-timezonename, Intl.DateTimeFormat-formatRange, Intl.DateTimeFormat-fractionalSecondDigits, Intl.DisplayNames-v2, Intl.DisplayNames
      Intl.DurationFormat, Intl.Era-monthcode, Intl.ListFormat, Intl.Locale-info, Intl.Locale, Intl.NumberFormat-unified
      Intl.NumberFormat-v3, Intl.RelativeTimeFormat, Intl.Segmenter, source-phase-imports-module-source, source-phase-imports, Temporal
  mode=all — each collected file executed BOTH sloppy and strict unless flagged noStrict/onlyStrict/module/raw, so the count above is EXECUTIONS, not files
  cpu: 102.87 s consumed of the 900s budget
  feature: 100.0% engaged (149985348/149985348 back-edges), 0 nested-gap
  drive-to-completion: 0  (no bytecode body was entered by C recursion under a flow — says NOTHING about C-to-C
                          recursion, which only engine/recgate.mjs measures)
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```

## part 8 of 9
```
==================== test262 (feature) ====================
  0/9245 errors, 0 leaks   (errors = spec-wrong under time-travel; bisect vs d0c2272)
  NOT RUN: 4784 excluded by test262.conf, 565 skipped for a feature — the count above is over what remained
    …NONE for an unlisted feature: every one matches a deliberate =skip in test262.conf [features], each of which names the capability whose arrival retires it —
      canonical-tz, decorators, import-defer, Intl-enumeration, intl-normative-optional, Intl.DateTimeFormat-datetimestyle
      Intl.DateTimeFormat-dayPeriod, Intl.DateTimeFormat-extend-timezonename, Intl.DateTimeFormat-formatRange, Intl.DateTimeFormat-fractionalSecondDigits, Intl.DisplayNames-v2, Intl.DisplayNames
      Intl.DurationFormat, Intl.Era-monthcode, Intl.ListFormat, Intl.Locale-info, Intl.Locale, Intl.NumberFormat-unified
      Intl.NumberFormat-v3, Intl.RelativeTimeFormat, Intl.Segmenter, source-phase-imports-module-source, source-phase-imports, Temporal
  mode=all — each collected file executed BOTH sloppy and strict unless flagged noStrict/onlyStrict/module/raw, so the count above is EXECUTIONS, not files
  cpu: 99.50 s consumed of the 900s budget
  feature: 100.0% engaged (190969753/190969753 back-edges), 0 nested-gap
  drive-to-completion: 0  (no bytecode body was entered by C recursion under a flow — says NOTHING about C-to-C
                          recursion, which only engine/recgate.mjs measures)
[rev] engine 56622bc3 (HEAD)
[rev] the compiled cone (engine/qjs, engine/test262.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the engine did not move during this run
===========================================================
```
