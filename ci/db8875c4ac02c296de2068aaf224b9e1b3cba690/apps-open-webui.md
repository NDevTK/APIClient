# open-webui at db8875c4ac02c296de2068aaf224b9e1b3cba690

```
open-webui: 810 endpoints stated, 452 in scripts, ended early: exit 101, in apps/open-webui/said.txt
  40M: 550 named, 403 of those in scripts (89.2%), 136 usable, 207 with an id from a list, 0 without the body that they take, 7 wrong, 0 that only the scripts state, 127 of 476 fields with a value that the page names
  100M: 584 named, 419 of those in scripts (92.7%), 150 usable, 257 with an id from a list, 0 without the body that they take, 11 wrong, 2 that only the scripts state, 153 of 544 fields with a value that the page names
  250M: 592 named, 420 of those in scripts (92.9%), 178 usable, 289 with an id from a list, 0 without the body that they take, 13 wrong, 4 that only the scripts state, 199 of 622 fields with a value that the page names
  215M: 592 named, 420 of those in scripts (92.9%), 178 usable, 289 with an id from a list, 0 without the body that they take, 13 wrong, 4 that only the scripts state, 199 of 622 fields with a value that the page names
  bodies: 238 of JSON, 238 valid, 90 with members that only the caller knows, 0 that the page makes empty; 8 forms
  fields of bodies: 162 of 162 name one that the page or some fetched script sends, 393 in all; 246 bodies
  fields of queries and bodies: 622, of them 193 sent, 6 compared, 0 offered, 423 without a value that the page names
  whole but for what a person types: 0
  whole but for identifiers of the server: 363 of 592 named (61.3%); without those too: 194 of 592 named (32.8%)
  values of bodies: 45 known, 121 example, 0 optional, 42 identifier, 213 made up; parts of addresses: 7 known, 62 example, 154 optional, 250 identifier, 53 made up
  ran: 0 of 0 scripts that came; 0 of their 0 functions
  not reached: 0 called, 0 not called, 32 not come
  not usable, lacks a part of the path, of an argument: 281
  not usable, lacks the whole body, of an argument: 27
  not usable, lacks a member of the body, of an argument: 16
  not usable, lacks a member of the body, of an argument and a part of the path, of an argument: 14
  not usable, lacks a part of the path, of an argument and the whole body, of an argument: 14
  not usable, lacks a part of the path, of what the page made of nothing: 11
  not usable, lacks the members of an object of the caller: 8
  not usable, lacks a part of the path, of an argument and the members of an object of the caller: 7
  not usable, lacks a member of the body, of an argument and a part of the path, of what the page made of nothing: 3
  one seed: how far two of them lie apart is not known, and --seed 0,1 says it
panicked soon: at 204230943 of the work, path 5929152 behind 1 acts, due 0, called Some(("getMsalInstance at 10:14795 of script 106", (10145, 230089), false, None, None)), made again false, composing false, given 199 answers, made up 1, aim false, kept false
panicked by: request 64 at 1 heard 0 of GET https://app.test/static/splash.png wants Whole Image behind File, came Failed, heard 0, had [(64, 0, false, false)]

thread 'main' (2721) panicked at renderer/solver/src/network.rs:812:34:
it waits for one of its requests
stack backtrace:
   0: __rustc::rust_begin_unwind
             at /rustc/4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25/library/std/src/panicking.rs:676:5
   1: core::panicking::panic_fmt
             at /rustc/4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25/library/core/src/panicking.rs:80:14
   2: core::panicking::panic_display::<&str>
             at /rustc/4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25/library/core/src/panicking.rs:259:5
   3: core::option::expect_failed
             at /rustc/4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25/library/core/src/option.rs:2262:5
   4: expect<&renderer_solver::network::Open>
             at /rustc/4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25/library/core/src/option.rs:971:21
   5: waits
             at ./renderer/solver/src/network.rs:812:34
   6: comes
             at ./renderer/solver/src/explorer.rs:1258:43
   7: refute
             at ./renderer/solver/src/explorer.rs:1161:69
   8: search
             at ./renderer/solver/src/explorer.rs:961:26
   9: turn
             at ./renderer/solver/src/explorer.rs:859:54
  10: main
             at ./renderer/solver/examples/explore.rs:310:30
  11: call_once<fn(), ()>
             at /rustc/4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25/library/core/src/ops/function.rs:250:5
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.
```
