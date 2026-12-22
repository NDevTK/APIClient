# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 823065352eed4b1f5a220d21ae5bb352f7651ea8
run: https://github.com/NDevTK/APIClient/actions/runs/51098956617 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 21
```
  Downloaded zmij v1.0.21
  Downloaded once_cell v1.21.4
  Downloaded thiserror-impl v2.0.18
  Downloaded toml_parser v1.1.2+spec-1.1.0
  Downloaded semver v1.0.28
  Downloaded serde_core v1.0.228
  Downloaded unicode-ident v1.0.24
  Downloaded thiserror v2.0.18
  Downloaded clap v4.6.1
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded rayon-core v1.13.0
  Downloaded serde v1.0.228
  Downloaded clap_builder v4.6.0
  Downloaded winnow v1.0.3
  Downloaded hashbrown v0.17.1
  Downloaded rayon v1.12.0
  Downloaded serde_json v1.0.150
  Downloaded syn v2.0.117
  Downloaded rustix v1.1.4
  Downloaded libc v0.2.186
  Downloaded linux-raw-sys v0.12.1
   Compiling serde_core v1.0.228
   Compiling proc-macro2 v1.0.106
   Compiling unicode-ident v1.0.24
   Compiling quote v1.0.45
   Compiling crossbeam-utils v0.8.21
   Compiling libc v0.2.186
   Compiling utf8parse v0.2.2
   Compiling zmij v1.0.21
   Compiling anstyle-parse v1.0.0
   Compiling crossbeam-epoch v0.9.18
   Compiling syn v2.0.117
   Compiling anstyle v1.0.14
   Compiling serde_json v1.0.150
   Compiling camino v1.2.2
   Compiling is_terminal_polyfill v1.70.2
   Compiling serde v1.0.228
   Compiling colorchoice v1.0.5
   Compiling anstyle-query v1.1.5
   Compiling getrandom v0.4.2
   Compiling rayon-core v1.13.0
   Compiling rustix v1.1.4
   Compiling thiserror v2.0.18
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.0
   Compiling bitflags v2.11.1
   Compiling linux-raw-sys v0.12.1
   Compiling winnow v1.0.3
   Compiling itoa v1.0.18
   Compiling memchr v2.8.0
   Compiling current_platform v0.2.0
   Compiling cfg-if v1.0.4
   Compiling anyhow v1.0.102
   Compiling strsim v0.11.1
   Compiling clap_builder v4.6.0
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling fastrand v2.4.1
   Compiling either v1.16.0
   Compiling rayon v1.12.0
   Compiling tempfile v3.27.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 20.37s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.myv7hZA7AE corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 218
```
"\001\000\000\000\000\000\000\033" # Uses: 347
" \000\000\000" # Uses: 364
"\003\265" # Uses: 344
"\301\000\000\000" # Uses: 328
"\006\001\000\000\000\000\000\000" # Uses: 327
"\020\000\000\000\000\000\000\000" # Uses: 318
"\377\377\011\200" # Uses: 314
"\000\000\000)" # Uses: 343
"\000\000\000\016" # Uses: 319
"\001\030" # Uses: 343
"\377\377\377\377\377\017\002\036" # Uses: 355
"\001\000\000\000\000\000\014\014" # Uses: 330
"\032\000" # Uses: 346
"\000\023" # Uses: 317
"!\000" # Uses: 353
"\001\000\000\000\000\000\014\032" # Uses: 310
"\001\000\000\000\000\000\000@" # Uses: 341
"\001\000\000\000\000\000\002p" # Uses: 349
"\012\002\000\000" # Uses: 307
"\001\000\000\000" # Uses: 300
"\007\000\000\000" # Uses: 281
"\340\377\377\377\377\377\377\377" # Uses: 293
"\321\002" # Uses: 294
"\377\377\377\377\377\377\377\007" # Uses: 290
"\345\000\000\000" # Uses: 319
"\377\377\377\022" # Uses: 310
"\001\014" # Uses: 263
"\005\000\000\000\000\000\000\000" # Uses: 265
"\377\013" # Uses: 270
"\003\000\000\000\000\000\000\000" # Uses: 265
"\023\000\000\000\000\000\000\000" # Uses: 277
"\377\377\017\000" # Uses: 226
"\037\377\377\377\377\377\377\377" # Uses: 280
"\013\014\000\000\000\000\000\000" # Uses: 254
"\000\000\000\000\000\000\001\305" # Uses: 274
"\377\377\377\377\377\377\377\017" # Uses: 252
"<\000" # Uses: 236
"\001\000\000\010" # Uses: 227
"\001\023" # Uses: 266
"\005\001" # Uses: 220
"\006\000" # Uses: 248
"\004\000" # Uses: 225
"\377\377" # Uses: 213
"\000\000" # Uses: 220
"\001\000\000\022" # Uses: 224
"\000\002" # Uses: 187
"\015\000" # Uses: 194
"\317\002\000\000" # Uses: 175
"\377\377\001\320" # Uses: 185
"\001\000\000\000\000\000\000\002" # Uses: 196
"\007\363" # Uses: 166
"\000\000\000\000\000\000\000 " # Uses: 165
"\000\022" # Uses: 176
"\031\000" # Uses: 166
"\001\000\000\000\000\000\000\017" # Uses: 165
"\001\000\000\000\000\000\001\273" # Uses: 144
"\000\006" # Uses: 156
"\226\006\000\000\000\000\000\000" # Uses: 117
"\377\377\377\000" # Uses: 112
"\001\000\000\000\000\000\033v" # Uses: 118
"\002\320" # Uses: 117
"\377\003\000\000" # Uses: 91
"\013\000\000\000\000\000\000\000" # Uses: 94
"\001\000\000\000\000\000\000Z" # Uses: 94
"\000\000\000\000\000\000\000)" # Uses: 87
"\025\000\000\000\000\000\000\000" # Uses: 82
"\001\000\000\000\000\000\000\010" # Uses: 90
"\000\004\000\000" # Uses: 96
"\377\377\377\001" # Uses: 93
"{\000\000\000\000\000\000\000" # Uses: 85
"F\000\000\000\000\000\000\000" # Uses: 77
"N\001\000\000\000\000\000\000" # Uses: 57
"\000\000\000\000\000\000\000\012" # Uses: 45
"\312\000\000\000\000\000\000\000" # Uses: 38
"\000\000\000\000\000\000\000\003" # Uses: 15
"\250\002\000\000\000\000\000\000" # Uses: 9
"\001\010\000\000" # Uses: 5
"/0\000\000\000\000\000\000" # Uses: 1
###### End of recommended dictionary. ######
Done 613202 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.myv7hZA7AE corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.8Z1KW052fn corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\003\240" # Uses: 1510
"\325\035\023" # Uses: 1535
"\177\000\000\001" # Uses: 1509
"\014\000\000\000\000\000\000\000" # Uses: 1446
"\200\000" # Uses: 1502
"\013\000\000\000" # Uses: 1505
"\377\377\377\377\377\377\002\240" # Uses: 1523
"\022\001\000\000\000\000\000\000" # Uses: 1532
"\000\000\000\000" # Uses: 1535
"_\002\000\000\000\000\000\000" # Uses: 1485
"\000\000\000\000\000\000\204\313" # Uses: 1475
"\023\000" # Uses: 1462
"\000\000\000\000\000\012\351\360" # Uses: 1544
"\201\000\000\000" # Uses: 1425
"\177\000" # Uses: 1462
"\014\000\000\000" # Uses: 1491
"\001\000\000\000\000\000\002\213" # Uses: 1465
"\341\232\001\000\000\000\000\000" # Uses: 1503
"\377\377\377\023" # Uses: 1484
"UUUUUUU\001" # Uses: 1450
"\000\000\000\024" # Uses: 1371
"\377\177" # Uses: 1451
"\377\017" # Uses: 1400
"\376\377\377\370" # Uses: 1388
"\001\000\000\001" # Uses: 1374
"\201\000\000\014" # Uses: 1375
"\002\000\000\000" # Uses: 1311
"\377\020" # Uses: 1392
"\001\000\000\006" # Uses: 1369
"\006\000\000\000" # Uses: 1356
"\377\377\377\017" # Uses: 1285
"U\035\016" # Uses: 1257
"\000\200" # Uses: 1314
"U\035\015" # Uses: 1301
"\010\377\377\377\377\377\377\377" # Uses: 1265
"\271\007\000\000\000\000\000\000" # Uses: 1252
"\000\003" # Uses: 1254
"(\000" # Uses: 1210
"\015\000\000\000" # Uses: 1235
"\006\000" # Uses: 1149
"\000\000\000\001" # Uses: 1160
"\001\000\000\000\000\000\000\001" # Uses: 1101
"\177\000\000\006" # Uses: 1131
"U\007#" # Uses: 1149
"\000\000\000\000\000\000\000\002" # Uses: 1144
"\000\000\000\000\000\000\000\004" # Uses: 1132
"\012\000\000\000\000\000\000\000" # Uses: 1081
"\000\025" # Uses: 1154
"\377\377" # Uses: 1150
"\030\000\000\000" # Uses: 1068
"\374\377\377\377" # Uses: 1027
"\377\377\377\377\377\377\377\000" # Uses: 978
"\016\000\000\000" # Uses: 968
"\376\377\377\326" # Uses: 901
"\200\000\000\000" # Uses: 757
"\012\000" # Uses: 802
"\000\000\000\000\000\000\001\023" # Uses: 779
"1\0220\020\006\003U\004\003\014\011bogusroot" # Uses: 744
"\000\000\000\000\000\000\001\377" # Uses: 751
"0\015\006\011*\206H\206\367\015\001\001\005\013\000" # Uses: 671
"\000\022" # Uses: 605
"\000\020" # Uses: 662
"\201\000" # Uses: 686
"1\0150\013\006\003U\004\003\014\004root" # Uses: 602
"VD\035\014\272GZ}$\253\254\023\226%\377\206\320\010\205\214" # Uses: 583
"\375\377\377\377" # Uses: 568
"\200\000\000\003" # Uses: 498
"\001\023" # Uses: 478
"\003\000\000\000" # Uses: 467
"\000\016" # Uses: 420
"\377\023" # Uses: 402
"\257\233:p\206E\010\255\002\315\374\375FH\202}Fc1\333" # Uses: 418
"\377\377\377\372" # Uses: 301
"\001\000\000\000" # Uses: 294
"\000\002" # Uses: 280
"\001%" # Uses: 213
"\360\035#" # Uses: 156
"0\015\006\011*\206H\206\367?\001\001\013\005\000" # Uses: 59
###### End of recommended dictionary. ######
Done 3155365 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.8Z1KW052fn corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.kQG8uj6EFg corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#48992004	REDUCE cov: 452 ft: 850 corp: 238/8636b lim: 4096 exec/s: 489920 rss: 42Mb L: 8/133 MS: 2 CopyPart-EraseBytes-
#49051440	REDUCE cov: 452 ft: 850 corp: 238/8635b lim: 4096 exec/s: 490514 rss: 42Mb L: 7/133 MS: 1 EraseBytes-
#49147258	REDUCE cov: 452 ft: 850 corp: 238/8629b lim: 4096 exec/s: 491472 rss: 42Mb L: 38/133 MS: 3 ChangeByte-CMP-EraseBytes- DE: "0,"-
#49443402	REDUCE cov: 452 ft: 850 corp: 238/8626b lim: 4096 exec/s: 489538 rss: 42Mb L: 49/133 MS: 4 ShuffleBytes-ChangeBit-EraseBytes-CMP- DE: "\001\000\000\025"-
#50098141	REDUCE cov: 452 ft: 850 corp: 238/8619b lim: 4096 exec/s: 491158 rss: 42Mb L: 42/133 MS: 4 ChangeBinInt-ChangeASCIIInt-PersAutoDict-EraseBytes- DE: "!\000\000\020"-
#50140807	REDUCE cov: 452 ft: 850 corp: 238/8613b lim: 4096 exec/s: 491576 rss: 42Mb L: 36/133 MS: 1 EraseBytes-
#50522475	REDUCE cov: 452 ft: 850 corp: 238/8612b lim: 4096 exec/s: 490509 rss: 42Mb L: 19/133 MS: 3 EraseBytes-PersAutoDict-ChangeBit- DE: "\004\000\000\300"-
#51570181	REDUCE cov: 452 ft: 850 corp: 238/8611b lim: 4096 exec/s: 491144 rss: 42Mb L: 18/133 MS: 1 EraseBytes-
#51687279	REDUCE cov: 452 ft: 850 corp: 238/8610b lim: 4096 exec/s: 492259 rss: 42Mb L: 7/133 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#51714711	REDUCE cov: 452 ft: 850 corp: 238/8609b lim: 4096 exec/s: 492521 rss: 42Mb L: 7/133 MS: 2 EraseBytes-ChangeBit-
#52562789	REDUCE cov: 452 ft: 850 corp: 238/8608b lim: 4096 exec/s: 491241 rss: 42Mb L: 17/133 MS: 3 InsertByte-EraseBytes-ChangeByte-
#52589342	REDUCE cov: 452 ft: 850 corp: 238/8603b lim: 4096 exec/s: 491489 rss: 42Mb L: 12/133 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#52759168	REDUCE cov: 452 ft: 850 corp: 238/8602b lim: 4096 exec/s: 493076 rss: 42Mb L: 11/133 MS: 1 EraseBytes-
#53402059	REDUCE cov: 452 ft: 850 corp: 238/8601b lim: 4096 exec/s: 489927 rss: 42Mb L: 6/133 MS: 1 EraseBytes-
#53801104	REDUCE cov: 452 ft: 850 corp: 238/8582b lim: 4096 exec/s: 493588 rss: 42Mb L: 50/133 MS: 5 CMP-ChangeBinInt-ChangeBit-EraseBytes-ChangeByte- DE: "\026\000\000\000\000\000\000\000"-
#53849037	REDUCE cov: 452 ft: 850 corp: 238/8581b lim: 4096 exec/s: 489536 rss: 42Mb L: 49/133 MS: 3 PersAutoDict-ChangeByte-EraseBytes- DE: "*\004"-
#54424784	REDUCE cov: 452 ft: 850 corp: 238/8580b lim: 4096 exec/s: 490313 rss: 42Mb L: 48/133 MS: 2 ChangeBit-EraseBytes-
#54574521	REDUCE cov: 452 ft: 850 corp: 238/8574b lim: 4096 exec/s: 491662 rss: 42Mb L: 20/133 MS: 2 EraseBytes-ChangeBinInt-
#54626167	REDUCE cov: 452 ft: 850 corp: 238/8573b lim: 4096 exec/s: 492127 rss: 42Mb L: 19/133 MS: 1 EraseBytes-
#54690649	REDUCE cov: 452 ft: 850 corp: 238/8572b lim: 4096 exec/s: 492708 rss: 42Mb L: 6/133 MS: 2 ChangeBit-EraseBytes-
#56622373	REDUCE cov: 452 ft: 850 corp: 238/8568b lim: 4096 exec/s: 492368 rss: 42Mb L: 51/133 MS: 4 EraseBytes-ChangeBit-InsertByte-ChangeASCIIInt-
#56818317	REDUCE cov: 452 ft: 850 corp: 238/8564b lim: 4096 exec/s: 489813 rss: 42Mb L: 52/133 MS: 4 ChangeBit-ChangeASCIIInt-EraseBytes-CopyPart-
#57004548	REDUCE cov: 452 ft: 850 corp: 238/8563b lim: 4096 exec/s: 491418 rss: 42Mb L: 51/133 MS: 1 EraseBytes-
#57066432	NEW    cov: 452 ft: 855 corp: 239/8595b lim: 4096 exec/s: 491952 rss: 42Mb L: 32/133 MS: 4 ChangeByte-CMP-ChangeByte-EraseBytes- DE: "0\003"-
#57403909	REDUCE cov: 452 ft: 855 corp: 239/8585b lim: 4096 exec/s: 490631 rss: 42Mb L: 85/133 MS: 2 EraseBytes-ChangeBinInt-
#59258149	DONE   cov: 452 ft: 855 corp: 239/8585b lim: 4096 exec/s: 489736 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 116765
"\000\000\000\200" # Uses: 116449
"\006\000\000\000\000\000\000\000" # Uses: 109601
"\015\000\000\300" # Uses: 116916
"\005\000\000\000\000\000\000\000" # Uses: 109482
" \000\000\020" # Uses: 116693
"\037\000\000\020" # Uses: 116788
"-\000\000\000\000\000\000\000" # Uses: 108606
"*\004" # Uses: 118032
"+\003" # Uses: 117712
"\001\000\000\000\000\000\000\000" # Uses: 109786
"\377\377\377\377\377\377\377\377" # Uses: 109170
"\201\000\000\032" # Uses: 116739
"*\003" # Uses: 117564
"\016\000\000\000" # Uses: 116707
"\004\000\000\300" # Uses: 116646
"\000\000\000\033" # Uses: 116560
"\001\000" # Uses: 117954
"\377\377\377\377\377\377\377\025" # Uses: 109227
"\001\000\000\000\000\000\000\015" # Uses: 109308
"*#" # Uses: 116822
"*\024" # Uses: 117230
"@\000\000\016" # Uses: 117058
"\001\000\000\000" # Uses: 116153
"\015\000\000@" # Uses: 116210
"\006\000\000\000" # Uses: 115567
"*\016" # Uses: 117283
"\377\377\377\377\377\377\377\002" # Uses: 108963
"7\000" # Uses: 117198
"\000\000\000\000\000\000\000\010" # Uses: 108956
"A\000\000l" # Uses: 116499
"\000\000\000\000" # Uses: 115802
"\377\377" # Uses: 116517
"*e" # Uses: 116343
"\003\000" # Uses: 115761
"!\000\000\020" # Uses: 114483
"(\003" # Uses: 115430
"\002\000\000 " # Uses: 112961
"\000\000\000\000\000\000\000-" # Uses: 104535
"*\277" # Uses: 107622
"\377\377\377\377\377\377\377\370" # Uses: 98542
"j\003" # Uses: 99961
"\016\000" # Uses: 75659
"\017\000\000\000" # Uses: 74654
"@\003" # Uses: 56999
"\032\000\000\300" # Uses: 53195
"\000\000\000\002" # Uses: 33326
"0," # Uses: 18069
"\001\000\000\025" # Uses: 17454
"\026\000\000\000\000\000\000\000" # Uses: 8652
"0\003" # Uses: 3806
###### End of recommended dictionary. ######
Done 59258149 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.kQG8uj6EFg corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.zcxiRs7Q9k corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"1\0350\033\006\003U\004\003\014\024test intermediatd ca" # Uses: 5127
"\000\000\000\000\000\000\000\034" # Uses: 5140
"U\035:" # Uses: 5115
"\000\000\000\000\000\000\000\202" # Uses: 5221
"\377\017" # Uses: 5176
"\201\000\000\000" # Uses: 5144
"1\0350\033\006\003U\004\003\014\024test intermediate c%" # Uses: 5215
"1\0350\033\006\003U\004\003\014\024test intermedia\202\232\337\274a" # Uses: 5125
"\357\001\000\000\000\000\000\000" # Uses: 5165
"\000\000" # Uses: 5335
"\000\000\001\275" # Uses: 5065
"\015\000" # Uses: 5230
"\331\000\000\000" # Uses: 5214
"\037\000\000\020" # Uses: 5305
"\010\000\000\000\000\000\000\000" # Uses: 5181
"!\000\000\020" # Uses: 4960
"\033\000\000\000\000\000\000\000" # Uses: 5038
"\000\000\000\000\000\000\000q" # Uses: 5179
"U\035\037" # Uses: 5120
"\001\000\000\000\000\000\000\010" # Uses: 5125
"\177\001\000\000\000\000\000\000" # Uses: 5183
"\001\000\000\000\000\000\001\032" # Uses: 5063
"\377\377\377\377\377\006!\031" # Uses: 5069
"\025\000\000\000\000\000\000\000" # Uses: 5107
"\014\000\000@" # Uses: 5120
"\000\000\000\024" # Uses: 5113
"\001\271" # Uses: 4975
"\377\177" # Uses: 4913
"\001\000\000\001" # Uses: 4940
"U\035\021" # Uses: 5042
"\025\000" # Uses: 5127
"\002\000\000\000\000\000\000\000" # Uses: 4941
")\001" # Uses: 4946
"U\035\017" # Uses: 4882
"\034\000\000\000\000\000\000\000" # Uses: 4787
"\001\000\000\000\000\000\004\344" # Uses: 4900
"p\001" # Uses: 4880
"1\0350\033\006\003U\004\003\014\024test i\377\216*rmediate c%" # Uses: 4741
"\001\000\000\200" # Uses: 4784
"U\035." # Uses: 4717
"\253\002\000\000\000\000\000\000" # Uses: 4719
"1\0350\033\006\003U\004\003\014\024test interme\222iate ca" # Uses: 4694
"\332\000\000\000" # Uses: 4685
"\335\001\000\000" # Uses: 4652
"\022\000\000\000" # Uses: 4582
"\000\000\000\000\000\000\000\013" # Uses: 4599
"\236\000\000\000" # Uses: 4656
"\001\000\000\014" # Uses: 4489
"\001\000\000\000\000\000\000\001" # Uses: 4603
"\377\377\377\377\377\377\377E" # Uses: 4543
"\367\377\377\377\377\377\377\177" # Uses: 4576
"\201\000\000\000\000\000\000\000" # Uses: 4539
"\001\000\000\000\000\000\000\351" # Uses: 4507
"1\0350\033\006\003U\004\003~\024Test Intermediate CA" # Uses: 4512
"\377\377\377\017" # Uses: 4478
"\356\377\377\377" # Uses: 4404
"\240\000\000\000" # Uses: 4422
"\000\000\000\000\000\000\000\023" # Uses: 4332
"\346\000\000\000\000\000\000\000" # Uses: 4395
"\012\000\000\000" # Uses: 4289
"1\0350\033\006\003U\004\003\014\024\324est intermediate ca" # Uses: 4398
"\372\000\000\000\000\000\000\000" # Uses: 4237
"\202\321\004\000\000\000\000\000" # Uses: 4066
"\020\000\000\000\000\000\000\000" # Uses: 3800
"\363\377\377\377" # Uses: 3654
"\377\377\377\377\377\377\000\330" # Uses: 3488
"\001\000\000\030" # Uses: 3477
"\377\377\377\032" # Uses: 3331
"\001\000\000\003" # Uses: 3130
"\001\025" # Uses: 3120
"\002\000" # Uses: 3072
"\000\211" # Uses: 2772
"1\0350\033\006\003U\004\003\014\024teu\0356intermediate ca" # Uses: 2789
"\006\000\000\000\000\000\000\000" # Uses: 2602
"\025\013\000\000\000\000\000\000" # Uses: 2297
"K\001\000\000\000\000\000\000" # Uses: 1945
"\000'" # Uses: 1941
"\020\000\000 " # Uses: 1291
###### End of recommended dictionary. ######
Done 8172749 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.zcxiRs7Q9k corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.nrSHDd5zxE corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\034" # Uses: 6618
"Limitects" # Uses: 6718
"Rersion" # Uses: 6659
"\372\377\377\377" # Uses: 6512
"\376\377\377\355" # Uses: 6470
"NumParent" # Uses: 6436
"BlockedSPKIs" # Uses: 6486
"\001\000\000\000\000\000:\"" # Uses: 6585
"Num" # Uses: 6477
"\000\000\000\000\000\000\000\200" # Uses: 6370
"NumPareVersi" # Uses: 6381
"\021\000" # Uses: 6372
"V562lAaGl56" # Uses: 6360
"\000\000\000\355" # Uses: 6215
"\027\000" # Uses: 6122
"\000\000\000\000\000\000\000\013" # Uses: 5750
"\000\000\000\000\000\002\241\223" # Uses: 5898
"\014C\352\213\315\351\374;\312\026Vd\254\202\025V~4\211\3259:\014\201\341\247\221A\231.\031S" # Uses: 5920
"\376\377\377\376" # Uses: 5922
"\000\000\000\200\000\000\000\000" # Uses: 5835
"LimitedSubj" # Uses: 5715
"BlockedSPKI" # Uses: 5685
"ContentTy" # Uses: 5685
"\000\000\000\020" # Uses: 5462
"t\000\000\000\000\000\000\000" # Uses: 5555
"\001\000\000\000\000\000\000\005" # Uses: 5515
"\000\000\000\360" # Uses: 5287
"\000\000\000\000\000\000\000\373" # Uses: 5285
"\004\000" # Uses: 5480
"QQQQQQQQQQQ" # Uses: 5233
" Ves" # Uses: 5116
"NumPWrets" # Uses: 5141
"L\000\000\000\000\000\000\000" # Uses: 5123
"\005\000\000\000\000\000\000\000" # Uses: 4801
"\002\000\000\000\000\000\000\000" # Uses: 4797
"\000\020" # Uses: 4789
"NumPts" # Uses: 4771
"CoNtypd" # Uses: 4638
"\377\377\377\377\377\377\377L" # Uses: 4624
"FeltaFrom" # Uses: 4854
"\001\000\000\000\000\000\000\307" # Uses: 4615
"<\000\000\000\000\000\000\000" # Uses: 4469
"\377\377\377\377\001!\336\334" # Uses: 4439
"\007\000\000\000\000\000\000\000" # Uses: 4266
")\000\000\000\000\000\000\000" # Uses: 4267
"\001\000\000\003" # Uses: 4289
"\004\000\000\000" # Uses: 4257
"\313\314\314\014" # Uses: 4197
"\000\000*,\261\017pr" # Uses: 4226
"\200\377\377\377\377\377\377\377" # Uses: 4086
"V\000\000\000" # Uses: 4108
"\015\000\000\000\000\000\000\000" # Uses: 4025
"DeltaFr" # Uses: 4019
"NumParentts" # Uses: 4028
"\001\000\000\000\000\000\000\010" # Uses: 4016
"\011\000\000\000\000\000\000\000" # Uses: 3929
"\374\377\377\377" # Uses: 3648
"\010\000\000\000\000\000\000\000" # Uses: 3309
"\377\377\377\377\377\377\377/" # Uses: 2814
"\000\000\000\000\000\000\000F" # Uses: 2822
"\001\000\000\000\000\000\000\012" # Uses: 2618
"\010\000" # Uses: 2234
"\366\377\377\377" # Uses: 1988
"\377\377\377\206" # Uses: 1698
"\002\000" # Uses: 1402
"\031\000" # Uses: 1220
"3\000\000\000\000\000\000\000" # Uses: 1095
"Limited" # Uses: 701
"\201\000\000\000" # Uses: 530
"\014\000" # Uses: 586
"\205\000\000\000\000\000\000\000" # Uses: 520
"\377\377\377\367" # Uses: 517
"\016\000\000\000" # Uses: 494
"\362\377\377\377" # Uses: 490
"\031\000\000\000\000\000\000\000" # Uses: 455
"N\217\002\261,*\000\000" # Uses: 455
"\001\000\000\000\000\000\000%" # Uses: 446
"\001\004" # Uses: 351
###### End of recommended dictionary. ######
Done 16143538 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.nrSHDd5zxE corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.HjMDRq6IDp corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\321\375\000\000" # Uses: 2991
"p\004" # Uses: 2927
"\377\177" # Uses: 3070
"&\000\000\000\000\000\000\000" # Uses: 2901
"\377\377\377\377\377\377\377\"" # Uses: 2954
"1\000\000\000\000\000\000\000" # Uses: 2983
"\007\010" # Uses: 2987
"45" # Uses: 2888
"\032\000\000\000" # Uses: 2919
"\011\000\000\000\000\000\000\000" # Uses: 2834
"\000\000\000\000\000\000\000\006" # Uses: 2840
"\000\000\000\000\000\000\000\013" # Uses: 2690
"\000\011" # Uses: 2693
"?\000\000\000\000\000\000\000" # Uses: 2706
"\375\377\000\000" # Uses: 2693
"\320\375\000\000" # Uses: 2701
"\000\00016" # Uses: 2640
"\000\000\000\000\000\000\000-" # Uses: 2528
"\001\000\230'" # Uses: 2615
"\376\320" # Uses: 2461
"\377\377\377\012" # Uses: 2535
"\000\000\000\000\000\000\000\012" # Uses: 2389
"\376\377" # Uses: 2559
"\001\000\000\000\000\000\0000" # Uses: 2398
"9\037" # Uses: 2386
"a\000\000\000\000\000\000\000" # Uses: 2427
"\200\000\000\013" # Uses: 2286
"\001\000\000\000\000\000\000\010" # Uses: 2313
"*9" # Uses: 2301
"\012\000\000\000\000\000\000\000" # Uses: 2259
"\377\377" # Uses: 2357
"\001\000\000\000\000\000\000\002" # Uses: 2187
"\0032" # Uses: 2258
"\025\000" # Uses: 2189
"\001\003" # Uses: 2119
"\003\000\000\000\000\000\000\000" # Uses: 2017
"\021\000\000\000\000\000\000\000" # Uses: 1956
"\011\034" # Uses: 1981
"\004\004" # Uses: 1896
"\000\000\000\003" # Uses: 1935
"\200\377\377\377\377\377\377\377" # Uses: 1897
"\000\000\000\000\000\000\000\020" # Uses: 1862
"\001\000\000\212" # Uses: 1891
"\201\000" # Uses: 1839
"\377\377\377\014" # Uses: 1782
"\000\0000\002" # Uses: 1772
"\377\377\377\377\377\377\377\033" # Uses: 1743
"\002\000\000\000\000\000\000\000" # Uses: 1667
"\000\000\000\000\000\000\000\002" # Uses: 1491
"\007[" # Uses: 1515
"[9" # Uses: 1554
"\004\000\000\000" # Uses: 1622
"$\000\000\300" # Uses: 1536
"\000\000\377\376" # Uses: 1451
"\000\377" # Uses: 1457
"\377\377\377\377\377\377\377\177" # Uses: 1440
"\001\000\000\000\000\000\000'" # Uses: 1406
"\001\000\000\000\000\000\000\017" # Uses: 1431
"\377\377\377\377\377\000\242\033" # Uses: 1317
"\036\000\000\300" # Uses: 1255
"\367*" # Uses: 1217
"\000\200" # Uses: 1226
"\000\000\375\360" # Uses: 1195
"41\000\000" # Uses: 1089
"\377\377\377\377\377\377\377\001" # Uses: 963
"\000\000\000\200" # Uses: 1027
"\005\000\000\000\000\000\000\000" # Uses: 996
"\001\000\000\000\000\000\000\001" # Uses: 831
"\000\000'\255" # Uses: 727
"\000\000\000\000\000\000\000\001" # Uses: 674
"\000\000\000\000\000\000\000\022" # Uses: 587
"\000\000\000\000\000\000\000\010" # Uses: 491
"\271\000\000\000" # Uses: 474
"*\000\000\000\000\000\000\000" # Uses: 371
"\200\000" # Uses: 225
"\377\377\376\376" # Uses: 179
"x\030\000\000" # Uses: 139
";\000\000\000\000\000\000\000" # Uses: 53
###### End of recommended dictionary. ######
Done 4368115 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.HjMDRq6IDp corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.GqZR777umt corpus/dns_hosts_parse -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000]" # Uses: 97
"2::0824" # Uses: 87
"\001\000\000\015" # Uses: 97
"\001\007" # Uses: 88
"\377\377\377w" # Uses: 82
"126.5" # Uses: 78
"7\377\037\020\000" # Uses: 78
"\001\000\000\000\000\000\000\023" # Uses: 78
"\254\000\000\000" # Uses: 80
"htststand" # Uses: 68
")\000\000\000\000\000\000\000" # Uses: 85
"v\000gi" # Uses: 75
"21" # Uses: 71
"0." # Uses: 68
"e15:0" # Uses: 74
"\377\377\377e" # Uses: 72
"\001\000\000*" # Uses: 50
"1.3.4" # Uses: 77
"\230\000" # Uses: 68
"\007\000" # Uses: 75
"23" # Uses: 63
"3." # Uses: 71
"D\000\000\000" # Uses: 58
"=\000\000\000" # Uses: 66
"j." # Uses: 48
"\365\000\000\000\000\000\000\000" # Uses: 80
"::0c1[\000" # Uses: 56
"&\000" # Uses: 60
"\001\003" # Uses: 50
"\001\000\000\000\000\000\000\016" # Uses: 65
"z\000\000\000" # Uses: 64
"ce1::" # Uses: 47
"**" # Uses: 41
"e00:i1" # Uses: 54
"\000\000\000\200\000\000\000\000" # Uses: 47
"1.sh" # Uses: 57
"\377\377 i" # Uses: 53
"\000*" # Uses: 47
"1u" # Uses: 47
"\001\000\000\000\000\000\000\001" # Uses: 44
"\000\000\000\313" # Uses: 41
"\376\377 \001" # Uses: 43
"\377\004" # Uses: 37
"\000\000\000\031" # Uses: 28
"\000\200" # Uses: 38
"\000\000!t" # Uses: 32
"aaaa*" # Uses: 27
"::3" # Uses: 37
"ocal1" # Uses: 23
"4\000" # Uses: 31
"\000\000\000\000\000\000\002\016" # Uses: 31
"\001\000\000\000\000\000\001<" # Uses: 26
"210" # Uses: 30
"1.2." # Uses: 21
"/ \377\377" # Uses: 29
"\377\020" # Uses: 19
"0x1" # Uses: 23
"\261\000\000\000\000\000\000\000" # Uses: 21
"z\000\000\000\000\000\000\000" # Uses: 19
"\015\000\000\000\000\000\000\000" # Uses: 25
"\000\000\000\034" # Uses: 20
"hts" # Uses: 17
"\377\002" # Uses: 23
"\377\377\002j" # Uses: 15
"fe08" # Uses: 14
"\325\3212.4.4" # Uses: 12
"\376\377\377\377\000\000\000\000" # Uses: 17
"127.*" # Uses: 18
"\000\000\377\377" # Uses: 18
"127.00.0.0" # Uses: 6
"0.4" # Uses: 7
"126." # Uses: 9
"\377y" # Uses: 5
"\377\377\377\377\377\377\377\026" # Uses: 3
"\0010" # Uses: 7
"\001\000\000\000\000\000\000," # Uses: 3
"193.5" # Uses: 0
"\214\000\000\000\000\000\000\000" # Uses: 0
###### End of recommended dictionary. ######
Done 2237256 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.GqZR777umt corpus/dns_hosts_parse`
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.yyF9PXStjc corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 122
```
#8024	REDUCE cov: 44 ft: 58 corp: 21/372b lim: 65 exec/s: 0 rss: 42Mb L: 16/44 MS: 2 InsertRepeatedBytes-EraseBytes-
#8251	REDUCE cov: 44 ft: 58 corp: 21/369b lim: 65 exec/s: 0 rss: 42Mb L: 30/44 MS: 2 ChangeBinInt-EraseBytes-
#8563	REDUCE cov: 44 ft: 58 corp: 21/359b lim: 65 exec/s: 0 rss: 42Mb L: 26/44 MS: 2 ChangeBit-EraseBytes-
#8619	REDUCE cov: 44 ft: 58 corp: 21/355b lim: 65 exec/s: 0 rss: 42Mb L: 13/44 MS: 1 EraseBytes-
#10701	REDUCE cov: 44 ft: 58 corp: 21/352b lim: 83 exec/s: 0 rss: 42Mb L: 41/41 MS: 2 ChangeBinInt-EraseBytes-
#11493	REDUCE cov: 44 ft: 58 corp: 21/351b lim: 89 exec/s: 0 rss: 42Mb L: 15/41 MS: 2 InsertByte-EraseBytes-
#12579	REDUCE cov: 44 ft: 59 corp: 22/419b lim: 95 exec/s: 0 rss: 42Mb L: 68/68 MS: 1 CopyPart-
#12950	REDUCE cov: 44 ft: 59 corp: 22/415b lim: 95 exec/s: 0 rss: 42Mb L: 25/68 MS: 1 EraseBytes-
#13304	REDUCE cov: 44 ft: 61 corp: 23/482b lim: 95 exec/s: 0 rss: 42Mb L: 67/68 MS: 4 InsertByte-ChangeBinInt-ChangeByte-CopyPart-
#15301	REDUCE cov: 44 ft: 61 corp: 23/471b lim: 113 exec/s: 0 rss: 42Mb L: 57/67 MS: 2 ChangeBit-EraseBytes-
#24422	REDUCE cov: 44 ft: 61 corp: 23/467b lim: 201 exec/s: 0 rss: 42Mb L: 37/67 MS: 1 EraseBytes-
#27213	REDUCE cov: 44 ft: 61 corp: 23/464b lim: 222 exec/s: 0 rss: 42Mb L: 64/64 MS: 1 EraseBytes-
#32441	REDUCE cov: 44 ft: 61 corp: 23/463b lim: 273 exec/s: 0 rss: 42Mb L: 18/64 MS: 3 PersAutoDict-CrossOver-EraseBytes- DE: "\000\000"-
#38794	REDUCE cov: 44 ft: 64 corp: 24/655b lim: 329 exec/s: 0 rss: 42Mb L: 192/192 MS: 3 CopyPart-ChangeBinInt-InsertRepeatedBytes-
#38811	REDUCE cov: 44 ft: 64 corp: 24/649b lim: 329 exec/s: 0 rss: 42Mb L: 186/186 MS: 2 CrossOver-EraseBytes-
#40686	REDUCE cov: 44 ft: 64 corp: 24/646b lim: 345 exec/s: 0 rss: 42Mb L: 183/183 MS: 5 CrossOver-ShuffleBytes-PersAutoDict-ChangeByte-EraseBytes- DE: "\001\000\000\000"-
#43334	REDUCE cov: 44 ft: 64 corp: 24/586b lim: 369 exec/s: 0 rss: 42Mb L: 123/123 MS: 3 ChangeByte-InsertByte-EraseBytes-
#43821	REDUCE cov: 44 ft: 64 corp: 24/553b lim: 369 exec/s: 0 rss: 42Mb L: 90/90 MS: 2 ChangeBit-EraseBytes-
#47777	REDUCE cov: 44 ft: 64 corp: 24/551b lim: 401 exec/s: 0 rss: 42Mb L: 24/90 MS: 1 EraseBytes-
#53608	REDUCE cov: 44 ft: 64 corp: 24/549b lim: 457 exec/s: 0 rss: 42Mb L: 16/90 MS: 1 EraseBytes-
#62234	REDUCE cov: 44 ft: 64 corp: 24/548b lim: 540 exec/s: 0 rss: 42Mb L: 63/90 MS: 1 EraseBytes-
#68076	REDUCE cov: 44 ft: 64 corp: 24/544b lim: 594 exec/s: 0 rss: 42Mb L: 53/90 MS: 2 ChangeByte-EraseBytes-
#68992	REDUCE cov: 44 ft: 64 corp: 24/543b lim: 603 exec/s: 0 rss: 42Mb L: 89/89 MS: 1 EraseBytes-
#77124	REDUCE cov: 44 ft: 64 corp: 24/542b lim: 675 exec/s: 0 rss: 42Mb L: 29/89 MS: 2 ChangeBit-EraseBytes-
#86752	REDUCE cov: 44 ft: 64 corp: 24/537b lim: 765 exec/s: 0 rss: 42Mb L: 84/84 MS: 3 InsertByte-ChangeBit-EraseBytes-
#114222	REDUCE cov: 44 ft: 64 corp: 24/533b lim: 1036 exec/s: 0 rss: 42Mb L: 59/84 MS: 5 PersAutoDict-PersAutoDict-ShuffleBytes-CopyPart-EraseBytes- DE: "\000\000"-"\000\000"-
#151244	REDUCE cov: 44 ft: 64 corp: 24/532b lim: 1396 exec/s: 0 rss: 42Mb L: 36/84 MS: 2 EraseBytes-ShuffleBytes-
#158755	REDUCE cov: 44 ft: 64 corp: 24/528b lim: 1466 exec/s: 0 rss: 42Mb L: 55/84 MS: 1 EraseBytes-
#165027	REDUCE cov: 44 ft: 64 corp: 24/520b lim: 1526 exec/s: 0 rss: 42Mb L: 16/84 MS: 2 EraseBytes-InsertByte-
#177895	REDUCE cov: 44 ft: 64 corp: 24/519b lim: 1646 exec/s: 0 rss: 42Mb L: 35/84 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#200161	REDUCE cov: 44 ft: 64 corp: 24/518b lim: 1866 exec/s: 0 rss: 42Mb L: 34/84 MS: 1 EraseBytes-
#228038	REDUCE cov: 44 ft: 64 corp: 24/516b lim: 2133 exec/s: 0 rss: 42Mb L: 51/84 MS: 2 InsertByte-EraseBytes-
#228175	REDUCE cov: 44 ft: 64 corp: 24/514b lim: 2133 exec/s: 0 rss: 42Mb L: 82/82 MS: 2 CopyPart-EraseBytes-
#237069	REDUCE cov: 44 ft: 64 corp: 24/513b lim: 2221 exec/s: 0 rss: 42Mb L: 81/81 MS: 4 ChangeBit-ChangeBit-ChangeByte-EraseBytes-
#263005	REDUCE cov: 44 ft: 64 corp: 24/512b lim: 2474 exec/s: 0 rss: 42Mb L: 24/81 MS: 1 EraseBytes-
#285028	REDUCE cov: 44 ft: 64 corp: 24/510b lim: 2683 exec/s: 0 rss: 42Mb L: 49/81 MS: 3 ChangeByte-CMP-EraseBytes- DE: "\377\377"-
#285946	REDUCE cov: 44 ft: 64 corp: 24/509b lim: 2683 exec/s: 0 rss: 42Mb L: 33/81 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#286423	REDUCE cov: 44 ft: 64 corp: 24/508b lim: 2683 exec/s: 0 rss: 42Mb L: 15/81 MS: 2 EraseBytes-CopyPart-
#313064	REDUCE cov: 44 ft: 64 corp: 24/507b lim: 2947 exec/s: 0 rss: 42Mb L: 48/81 MS: 1 EraseBytes-
#347781	REDUCE cov: 44 ft: 64 corp: 24/506b lim: 3288 exec/s: 0 rss: 42Mb L: 23/81 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#364651	REDUCE cov: 44 ft: 64 corp: 24/499b lim: 3453 exec/s: 0 rss: 42Mb L: 17/81 MS: 5 CrossOver-PersAutoDict-ChangeByte-ChangeBit-CrossOver- DE: "\000\000"-
#375885	REDUCE cov: 44 ft: 64 corp: 24/498b lim: 3563 exec/s: 0 rss: 42Mb L: 14/81 MS: 4 ChangeByte-CopyPart-ChangeBinInt-EraseBytes-
#404252	REDUCE cov: 44 ft: 64 corp: 24/496b lim: 3838 exec/s: 0 rss: 42Mb L: 21/81 MS: 2 EraseBytes-CrossOver-
#450772	REDUCE cov: 44 ft: 64 corp: 24/490b lim: 4096 exec/s: 0 rss: 42Mb L: 49/81 MS: 5 ShuffleBytes-EraseBytes-CopyPart-ChangeByte-EraseBytes-
#451038	REDUCE cov: 44 ft: 64 corp: 24/488b lim: 4096 exec/s: 0 rss: 42Mb L: 47/81 MS: 1 EraseBytes-
#458625	REDUCE cov: 44 ft: 64 corp: 24/482b lim: 4096 exec/s: 0 rss: 42Mb L: 22/81 MS: 2 EraseBytes-CrossOver-
#478354	REDUCE cov: 44 ft: 64 corp: 24/481b lim: 4096 exec/s: 0 rss: 42Mb L: 21/81 MS: 4 ShuffleBytes-ChangeBit-EraseBytes-InsertByte-
#498360	REDUCE cov: 44 ft: 64 corp: 24/480b lim: 4096 exec/s: 0 rss: 42Mb L: 47/81 MS: 1 EraseBytes-
#522814	REDUCE cov: 44 ft: 64 corp: 24/478b lim: 4096 exec/s: 0 rss: 42Mb L: 27/81 MS: 4 InsertByte-EraseBytes-ShuffleBytes-CrossOver-
#527395	REDUCE cov: 44 ft: 64 corp: 24/473b lim: 4096 exec/s: 0 rss: 42Mb L: 22/81 MS: 1 EraseBytes-
#545082	REDUCE cov: 44 ft: 64 corp: 24/471b lim: 4096 exec/s: 0 rss: 42Mb L: 20/81 MS: 2 ChangeBit-EraseBytes-
#556583	REDUCE cov: 44 ft: 64 corp: 24/470b lim: 4096 exec/s: 0 rss: 42Mb L: 19/81 MS: 1 EraseBytes-
#754756	REDUCE cov: 44 ft: 64 corp: 24/469b lim: 4096 exec/s: 0 rss: 42Mb L: 32/81 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#791362	REDUCE cov: 44 ft: 64 corp: 24/468b lim: 4096 exec/s: 0 rss: 42Mb L: 31/81 MS: 1 EraseBytes-
#835239	REDUCE cov: 44 ft: 64 corp: 24/466b lim: 4096 exec/s: 0 rss: 42Mb L: 45/81 MS: 2 CopyPart-EraseBytes-
#886437	REDUCE cov: 44 ft: 64 corp: 24/464b lim: 4096 exec/s: 0 rss: 42Mb L: 29/81 MS: 3 EraseBytes-InsertByte-CrossOver-
#1019025	REDUCE cov: 44 ft: 64 corp: 24/462b lim: 4096 exec/s: 0 rss: 42Mb L: 79/79 MS: 3 CMP-ChangeASCIIInt-EraseBytes- DE: "\001\000"-
#1499816	REDUCE cov: 44 ft: 64 corp: 24/461b lim: 4096 exec/s: 1499816 rss: 42Mb L: 46/79 MS: 3 EraseBytes-ChangeByte-CrossOver-
#1513478	REDUCE cov: 44 ft: 64 corp: 24/459b lim: 4096 exec/s: 1513478 rss: 42Mb L: 31/79 MS: 2 EraseBytes-ChangeBit-
#1515350	REDUCE cov: 44 ft: 64 corp: 24/457b lim: 4096 exec/s: 1515350 rss: 42Mb L: 44/79 MS: 2 EraseBytes-PersAutoDict- DE: "\377\377"-
#1563666	REDUCE cov: 44 ft: 64 corp: 24/456b lim: 4096 exec/s: 1563666 rss: 42Mb L: 43/79 MS: 1 EraseBytes-
#1844822	REDUCE cov: 44 ft: 64 corp: 24/454b lim: 4096 exec/s: 1844822 rss: 42Mb L: 77/77 MS: 1 EraseBytes-
#2911964	REDUCE cov: 44 ft: 64 corp: 24/450b lim: 4096 exec/s: 2911964 rss: 42Mb L: 27/77 MS: 2 EraseBytes-CrossOver-
#3113565	REDUCE cov: 44 ft: 64 corp: 24/448b lim: 4096 exec/s: 1556782 rss: 42Mb L: 25/77 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#3937123	REDUCE cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 1968561 rss: 42Mb L: 23/77 MS: 3 CMP-CrossOver-EraseBytes- DE: "\001\000\000\000"-
#4194304	pulse  cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 2097152 rss: 42Mb
#8388608	pulse  cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 1677721 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 1525201 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 1525201 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 1525201 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 1508064 rss: 42Mb
#181818901	DONE   cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 1502635 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 3392260
"\"\000\000\000\000\000\000\000" # Uses: 3249846
"\001\000\000\000" # Uses: 3340192
"\377\377" # Uses: 3386517
"\001\000" # Uses: 3365835
###### End of recommended dictionary. ######
Done 181818901 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.yyF9PXStjc corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.9hf3janfHN corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#19296211	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 216811 rss: 42Mb L: 290/2832 MS: 2 EraseBytes-CopyPart-
#19512308	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 216803 rss: 42Mb L: 1088/2832 MS: 2 EraseBytes-CopyPart-
#19763999	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217186 rss: 42Mb L: 2729/2832 MS: 1 EraseBytes-
#19939362	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 216732 rss: 42Mb L: 1311/2832 MS: 3 ShuffleBytes-InsertByte-EraseBytes-
#20223123	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217452 rss: 42Mb L: 1424/2832 MS: 1 EraseBytes-
#20480212	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217874 rss: 42Mb L: 22/2832 MS: 4 EraseBytes-ChangeByte-PersAutoDict-EraseBytes- DE: "\003www\006g\225\220gle\003com\000\000\001\000\001"-
#20724348	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218151 rss: 42Mb L: 91/2832 MS: 1 EraseBytes-
#21458770	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218967 rss: 42Mb L: 99/2832 MS: 2 CopyPart-EraseBytes-
#21624477	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218429 rss: 42Mb L: 1079/2832 MS: 2 EraseBytes-CMP- DE: "\377!"-
#21687708	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 219067 rss: 42Mb L: 98/2832 MS: 1 EraseBytes-
#21983794	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217661 rss: 42Mb L: 89/2832 MS: 1 EraseBytes-
#22168175	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217335 rss: 42Mb L: 259/2832 MS: 1 EraseBytes-
#22240456	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218043 rss: 42Mb L: 252/2832 MS: 1 EraseBytes-
#22246865	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218106 rss: 42Mb L: 32/2832 MS: 4 CopyPart-EraseBytes-ChangeBit-InsertByte-
#22458651	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218045 rss: 42Mb L: 233/2832 MS: 1 EraseBytes-
#22482787	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218279 rss: 42Mb L: 1423/2832 MS: 1 EraseBytes-
#22593513	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217245 rss: 42Mb L: 2721/2832 MS: 1 EraseBytes-
#23182443	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218702 rss: 42Mb L: 15/2832 MS: 5 EraseBytes-EraseBytes-EraseBytes-InsertRepeatedBytes-EraseBytes-
#23480287	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217410 rss: 42Mb L: 67/2832 MS: 4 ShuffleBytes-ChangeByte-ChangeBit-EraseBytes-
#24184424	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217877 rss: 42Mb L: 53/2832 MS: 2 ChangeByte-EraseBytes-
#24339326	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 219273 rss: 42Mb L: 63/2832 MS: 2 ChangeASCIIInt-EraseBytes-
#24364127	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217536 rss: 42Mb L: 56/2832 MS: 1 EraseBytes-
#24763127	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 219142 rss: 42Mb L: 1072/2832 MS: 5 InsertByte-EraseBytes-ChangeBit-ShuffleBytes-InsertByte-
#25094513	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218213 rss: 42Mb L: 229/2832 MS: 1 EraseBytes-
#25239804	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217584 rss: 42Mb L: 21/2832 MS: 1 EraseBytes-
#25340635	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218453 rss: 42Mb L: 16/2832 MS: 1 EraseBytes-
#25641933	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 219161 rss: 42Mb L: 366/2832 MS: 3 ChangeByte-EraseBytes-CopyPart-
#25993119	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218429 rss: 42Mb L: 227/2832 MS: 1 CrossOver-
#26177660	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218147 rss: 42Mb L: 288/2832 MS: 1 EraseBytes-
#26258181	REDUCE cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 218818 rss: 42Mb L: 258/2832 MS: 1 EraseBytes-
#26333476	DONE   cov: 247 ft: 694 corp: 133/25Kb lim: 4096 exec/s: 217632 rss: 42Mb
###### Recommended dictionary. ######
"\013\000\000\000\000\000\000\000" # Uses: 57148
"\001\000\000\000\000\000\000." # Uses: 56565
"\004\000\000\000\000\000\000\000" # Uses: 57560
"\377\377\377\377" # Uses: 57082
"\377\377\377\377\377\377\377\377" # Uses: 56924
"\377\000\000\000\000\000\000\000" # Uses: 56849
"\002\000\000\000\000\000\000\000" # Uses: 57453
"\004name\0044est\000\000\034\000\001" # Uses: 56866
"\030\000\000\000\000\000\000\000" # Uses: 57561
".\000\000\000\000\000\000\000" # Uses: 57229
"\377\377" # Uses: 57190
"\020\000" # Uses: 56837
"\377\377\377\211" # Uses: 56642
"\000\000\000\000\000\000\000\026" # Uses: 57036
"\000\000\000\000\000\000\000\010" # Uses: 56849
"\003www\006g\225\220gle\003com\000\000\001\000\001" # Uses: 55791
"\001\000\000\000\000\000\000\000" # Uses: 56728
"\377\377\377\232" # Uses: 56739
"W\000\000\000\000\000\000\000" # Uses: 56392
"\003www\006google\003com\000\000\001\000\001" # Uses: 56164
"\000H" # Uses: 56303
"\001\000\000d" # Uses: 56751
"\011\000\000\000\000\000\000\000" # Uses: 56062
"\377\377\377\377\377\377\377," # Uses: 56483
"\000\000\000Y" # Uses: 56594
"\220\000\000\000" # Uses: 55830
"\377\377\377\372" # Uses: 56246
"\000\000\000\225" # Uses: 56235
"\365\377\377\377" # Uses: 55825
"\264\001\000\000\000\000\000\000" # Uses: 55934
"\377\377\377\012" # Uses: 56293
"\001\000" # Uses: 56177
"\000\000\000\000\000\000\000\277" # Uses: 55856
"\377\377\377\377\377\377\377\000" # Uses: 55852
"O\000\000\000\000\000\000\000" # Uses: 55480
"\376\377\377\323" # Uses: 53186
"8\000" # Uses: 49166
"\016\000\000\000" # Uses: 47773
"\001\000\000\235" # Uses: 46219
"T\000\000\000\000\000\000\000" # Uses: 45947
"\233\000" # Uses: 43354
"\000e" # Uses: 43382
"\377\017" # Uses: 39090
"\000\201\200\000\001" # Uses: 20861
"\003www\006google\003coms\000\001\000\001" # Uses: 19750
"\377!" # Uses: 9411
###### End of recommended dictionary. ######
Done 26333476 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.9hf3janfHN corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.duzXwTsogS corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#2405898	REDUCE cov: 101 ft: 280 corp: 63/1360b lim: 4096 exec/s: 1202949 rss: 42Mb L: 69/131 MS: 1 CrossOver-
#3362296	REDUCE cov: 101 ft: 280 corp: 63/1359b lim: 4096 exec/s: 1120765 rss: 42Mb L: 69/131 MS: 1 EraseBytes-
#3519649	REDUCE cov: 101 ft: 280 corp: 63/1357b lim: 4096 exec/s: 1173216 rss: 42Mb L: 67/131 MS: 3 ChangeByte-EraseBytes-ChangeBit-
#3861277	NEW    cov: 101 ft: 282 corp: 64/1426b lim: 4096 exec/s: 1287092 rss: 42Mb L: 69/131 MS: 3 ChangeASCIIInt-ChangeBinInt-CopyPart-
#4194304	pulse  cov: 101 ft: 282 corp: 64/1426b lim: 4096 exec/s: 1398101 rss: 42Mb
#4892219	REDUCE cov: 101 ft: 282 corp: 64/1425b lim: 4096 exec/s: 1223054 rss: 42Mb L: 20/131 MS: 2 ChangeBit-EraseBytes-
#8388608	pulse  cov: 101 ft: 282 corp: 64/1425b lim: 4096 exec/s: 1048576 rss: 42Mb
#9093831	REDUCE cov: 101 ft: 282 corp: 64/1421b lim: 4096 exec/s: 1010425 rss: 42Mb L: 17/131 MS: 2 ChangeBinInt-EraseBytes-
#9161569	REDUCE cov: 101 ft: 282 corp: 64/1420b lim: 4096 exec/s: 1017952 rss: 42Mb L: 16/131 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#9457505	REDUCE cov: 101 ft: 282 corp: 64/1416b lim: 4096 exec/s: 1050833 rss: 42Mb L: 12/131 MS: 1 EraseBytes-
#9761917	REDUCE cov: 101 ft: 282 corp: 64/1410b lim: 4096 exec/s: 976191 rss: 42Mb L: 9/131 MS: 2 EraseBytes-CrossOver-
#12987717	REDUCE cov: 101 ft: 282 corp: 64/1409b lim: 4096 exec/s: 999055 rss: 42Mb L: 18/131 MS: 5 CrossOver-EraseBytes-InsertByte-CrossOver-ChangeBit-
#14697035	REDUCE cov: 101 ft: 282 corp: 64/1404b lim: 4096 exec/s: 979802 rss: 42Mb L: 64/131 MS: 3 EraseBytes-PersAutoDict-ChangeBinInt- DE: "\001\007"-
#15126326	REDUCE cov: 101 ft: 282 corp: 64/1403b lim: 4096 exec/s: 945395 rss: 42Mb L: 63/131 MS: 1 EraseBytes-
#16777216	pulse  cov: 101 ft: 282 corp: 64/1403b lim: 4096 exec/s: 932067 rss: 42Mb
#17955873	REDUCE cov: 101 ft: 282 corp: 64/1401b lim: 4096 exec/s: 945045 rss: 42Mb L: 6/131 MS: 2 EraseBytes-ChangeBit-
#21135027	REDUCE cov: 101 ft: 282 corp: 64/1398b lim: 4096 exec/s: 918914 rss: 42Mb L: 64/131 MS: 4 ChangeASCIIInt-ChangeASCIIInt-CrossOver-EraseBytes-
#21155620	REDUCE cov: 101 ft: 282 corp: 64/1397b lim: 4096 exec/s: 919809 rss: 42Mb L: 63/131 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#21992683	NEW    cov: 101 ft: 286 corp: 65/1418b lim: 4096 exec/s: 956203 rss: 42Mb L: 21/131 MS: 3 ShuffleBytes-ChangeBinInt-PersAutoDict- DE: "\000\006"-
#22119441	REDUCE cov: 101 ft: 291 corp: 66/1546b lim: 4096 exec/s: 921643 rss: 42Mb L: 128/131 MS: 3 ChangeByte-CrossOver-CrossOver-
#22224617	NEW    cov: 101 ft: 294 corp: 67/1720b lim: 4096 exec/s: 926025 rss: 42Mb L: 174/174 MS: 1 CrossOver-
#22255748	REDUCE cov: 101 ft: 294 corp: 67/1717b lim: 4096 exec/s: 927322 rss: 42Mb L: 171/171 MS: 1 EraseBytes-
#22294485	REDUCE cov: 101 ft: 294 corp: 67/1699b lim: 4096 exec/s: 928936 rss: 42Mb L: 153/153 MS: 2 InsertRepeatedBytes-EraseBytes-
#22315921	REDUCE cov: 101 ft: 294 corp: 67/1689b lim: 4096 exec/s: 929830 rss: 42Mb L: 143/143 MS: 1 EraseBytes-
#22330268	REDUCE cov: 101 ft: 294 corp: 67/1682b lim: 4096 exec/s: 930427 rss: 42Mb L: 136/136 MS: 2 ShuffleBytes-EraseBytes-
#22623245	REDUCE cov: 101 ft: 294 corp: 67/1678b lim: 4096 exec/s: 942635 rss: 42Mb L: 124/136 MS: 2 ChangeByte-EraseBytes-
#22664877	REDUCE cov: 101 ft: 294 corp: 67/1676b lim: 4096 exec/s: 944369 rss: 42Mb L: 134/134 MS: 2 CopyPart-EraseBytes-
#23116444	REDUCE cov: 101 ft: 294 corp: 67/1675b lim: 4096 exec/s: 924657 rss: 42Mb L: 133/133 MS: 2 ChangeASCIIInt-EraseBytes-
#23750476	REDUCE cov: 101 ft: 294 corp: 67/1674b lim: 4096 exec/s: 950019 rss: 42Mb L: 62/133 MS: 2 ChangeByte-EraseBytes-
#23758418	REDUCE cov: 101 ft: 294 corp: 67/1673b lim: 4096 exec/s: 950336 rss: 42Mb L: 61/133 MS: 2 ChangeASCIIInt-EraseBytes-
#23840487	REDUCE cov: 101 ft: 294 corp: 67/1672b lim: 4096 exec/s: 916941 rss: 42Mb L: 60/133 MS: 4 ChangeBit-CrossOver-InsertByte-EraseBytes-
#23910609	REDUCE cov: 101 ft: 294 corp: 67/1669b lim: 4096 exec/s: 919638 rss: 42Mb L: 130/131 MS: 2 ChangeBinInt-EraseBytes-
#24151360	REDUCE cov: 101 ft: 311 corp: 68/1793b lim: 4096 exec/s: 928898 rss: 42Mb L: 124/131 MS: 1 CopyPart-
#24298714	REDUCE cov: 101 ft: 311 corp: 68/1791b lim: 4096 exec/s: 934565 rss: 42Mb L: 19/131 MS: 4 ShuffleBytes-EraseBytes-CopyPart-ChangeBit-
#24925135	REDUCE cov: 101 ft: 311 corp: 68/1789b lim: 4096 exec/s: 923153 rss: 42Mb L: 128/131 MS: 1 EraseBytes-
#25114392	REDUCE cov: 101 ft: 311 corp: 68/1788b lim: 4096 exec/s: 930162 rss: 42Mb L: 127/131 MS: 2 CrossOver-EraseBytes-
#25577973	NEW    cov: 101 ft: 315 corp: 69/1809b lim: 4096 exec/s: 947332 rss: 42Mb L: 21/131 MS: 1 CopyPart-
#26846329	REDUCE cov: 101 ft: 315 corp: 69/1806b lim: 4096 exec/s: 925735 rss: 42Mb L: 124/131 MS: 1 EraseBytes-
#27705845	NEW    cov: 101 ft: 319 corp: 70/1827b lim: 4096 exec/s: 923528 rss: 42Mb L: 21/131 MS: 1 CopyPart-
#27790568	REDUCE cov: 101 ft: 319 corp: 70/1826b lim: 4096 exec/s: 926352 rss: 42Mb L: 20/131 MS: 3 EraseBytes-PersAutoDict-ChangeByte- DE: "\001\007"-
#27850369	REDUCE cov: 101 ft: 319 corp: 70/1825b lim: 4096 exec/s: 928345 rss: 42Mb L: 19/131 MS: 1 EraseBytes-
#27895523	REDUCE cov: 101 ft: 319 corp: 70/1824b lim: 4096 exec/s: 929850 rss: 42Mb L: 18/131 MS: 4 ShuffleBytes-CopyPart-EraseBytes-EraseBytes-
#31191017	REDUCE cov: 101 ft: 319 corp: 70/1823b lim: 4096 exec/s: 945182 rss: 42Mb L: 5/131 MS: 4 CopyPart-EraseBytes-ChangeBinInt-PersAutoDict- DE: "\001\007"-
#31688020	REDUCE cov: 101 ft: 319 corp: 70/1822b lim: 4096 exec/s: 932000 rss: 42Mb L: 9/131 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#31700321	REDUCE cov: 101 ft: 319 corp: 70/1821b lim: 4096 exec/s: 932362 rss: 42Mb L: 8/131 MS: 1 EraseBytes-
#31794582	REDUCE cov: 101 ft: 319 corp: 70/1819b lim: 4096 exec/s: 935134 rss: 42Mb L: 6/131 MS: 1 EraseBytes-
#32322843	REDUCE cov: 101 ft: 319 corp: 70/1818b lim: 4096 exec/s: 950671 rss: 42Mb L: 17/131 MS: 1 EraseBytes-
#32538676	REDUCE cov: 101 ft: 319 corp: 70/1817b lim: 4096 exec/s: 929676 rss: 42Mb L: 16/131 MS: 1 EraseBytes-
#33554432	pulse  cov: 101 ft: 319 corp: 70/1817b lim: 4096 exec/s: 932067 rss: 42Mb
#44561766	REDUCE cov: 101 ft: 319 corp: 70/1812b lim: 4096 exec/s: 948122 rss: 42Mb L: 10/131 MS: 3 ShuffleBytes-InsertByte-EraseBytes-
#49764399	REDUCE cov: 101 ft: 319 corp: 70/1810b lim: 4096 exec/s: 957007 rss: 42Mb L: 47/131 MS: 3 InsertByte-EraseBytes-ChangeBit-
#61358361	REDUCE cov: 101 ft: 319 corp: 70/1805b lim: 4096 exec/s: 973942 rss: 42Mb L: 13/131 MS: 2 EraseBytes-EraseBytes-
#61421283	REDUCE cov: 101 ft: 319 corp: 70/1803b lim: 4096 exec/s: 974941 rss: 42Mb L: 11/131 MS: 2 CopyPart-EraseBytes-
#61433969	REDUCE cov: 101 ft: 319 corp: 70/1802b lim: 4096 exec/s: 975142 rss: 42Mb L: 10/131 MS: 1 EraseBytes-
#64628307	REDUCE cov: 101 ft: 319 corp: 70/1801b lim: 4096 exec/s: 964601 rss: 42Mb L: 20/131 MS: 3 CMP-EraseBytes-ChangeBit- DE: "\000\006"-
#65612735	REDUCE cov: 101 ft: 319 corp: 70/1799b lim: 4096 exec/s: 964893 rss: 42Mb L: 19/131 MS: 3 InsertByte-ChangeBit-EraseBytes-
#66714953	REDUCE cov: 101 ft: 319 corp: 70/1795b lim: 4096 exec/s: 966883 rss: 42Mb L: 15/131 MS: 3 ChangeBinInt-EraseBytes-CrossOver-
#67108864	pulse  cov: 101 ft: 319 corp: 70/1795b lim: 4096 exec/s: 972592 rss: 42Mb
#74760923	REDUCE cov: 101 ft: 319 corp: 70/1786b lim: 4096 exec/s: 970921 rss: 42Mb L: 11/131 MS: 5 CrossOver-ShuffleBytes-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#75780365	REDUCE cov: 101 ft: 319 corp: 70/1782b lim: 4096 exec/s: 971543 rss: 42Mb L: 6/131 MS: 2 ChangeBinInt-EraseBytes-
#75857098	REDUCE cov: 101 ft: 319 corp: 70/1781b lim: 4096 exec/s: 972526 rss: 42Mb L: 5/131 MS: 3 InsertByte-CrossOver-EraseBytes-
#82699482	REDUCE cov: 101 ft: 319 corp: 70/1780b lim: 4096 exec/s: 984517 rss: 42Mb L: 20/131 MS: 4 CopyPart-ChangeBit-ChangeBit-EraseBytes-
#89112734	REDUCE cov: 101 ft: 319 corp: 70/1776b lim: 4096 exec/s: 979260 rss: 42Mb L: 17/131 MS: 2 EraseBytes-CrossOver-
#89353685	REDUCE cov: 101 ft: 319 corp: 70/1773b lim: 4096 exec/s: 981908 rss: 42Mb L: 14/131 MS: 1 EraseBytes-
#90953142	REDUCE cov: 101 ft: 319 corp: 70/1772b lim: 4096 exec/s: 988621 rss: 42Mb L: 13/131 MS: 2 ShuffleBytes-EraseBytes-
#91264969	REDUCE cov: 101 ft: 319 corp: 70/1771b lim: 4096 exec/s: 981343 rss: 42Mb L: 12/131 MS: 2 ChangeBit-EraseBytes-
#91674825	REDUCE cov: 101 ft: 319 corp: 70/1770b lim: 4096 exec/s: 985750 rss: 42Mb L: 11/131 MS: 1 EraseBytes-
#106342559	REDUCE cov: 101 ft: 319 corp: 70/1769b lim: 4096 exec/s: 993855 rss: 42Mb L: 20/131 MS: 4 ChangeByte-ChangeBit-EraseBytes-CopyPart-
#108975103	REDUCE cov: 101 ft: 319 corp: 70/1764b lim: 4096 exec/s: 990682 rss: 42Mb L: 10/131 MS: 4 EraseBytes-CopyPart-CrossOver-EraseBytes-
#111446620	REDUCE cov: 101 ft: 319 corp: 70/1763b lim: 4096 exec/s: 995059 rss: 42Mb L: 48/131 MS: 2 EraseBytes-ChangeBit-
#112296114	REDUCE cov: 101 ft: 320 corp: 71/2033b lim: 4096 exec/s: 993770 rss: 42Mb L: 270/270 MS: 4 InsertRepeatedBytes-PersAutoDict-CrossOver-InsertRepeatedBytes- DE: "\001\007"-
#112298549	REDUCE cov: 101 ft: 320 corp: 71/2031b lim: 4096 exec/s: 993792 rss: 42Mb L: 268/268 MS: 5 ChangeByte-EraseBytes-ChangeBit-PersAutoDict-InsertRepeatedBytes- DE: "\001\007"-
#112501221	REDUCE cov: 101 ft: 320 corp: 71/2030b lim: 4096 exec/s: 995586 rss: 42Mb L: 267/267 MS: 2 ChangeASCIIInt-EraseBytes-
#112601240	REDUCE cov: 101 ft: 320 corp: 71/2029b lim: 4096 exec/s: 996471 rss: 42Mb L: 14/267 MS: 4 EraseBytes-ShuffleBytes-ChangeBit-CopyPart-
#120210740	DONE   cov: 101 ft: 320 corp: 71/2029b lim: 4096 exec/s: 993477 rss: 42Mb
###### Recommended dictionary. ######
"\001\007" # Uses: 5605583
"\000\006" # Uses: 5499407
###### End of recommended dictionary. ######
Done 120210740 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.duzXwTsogS corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.GBjJJixWqR corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"R\000" # Uses: 1295
"\377\377\377\377\377\377\377\007" # Uses: 1297
"\032\000" # Uses: 1256
"[\000\000\000" # Uses: 1283
"\003\000\000\000" # Uses: 1210
"\000\231" # Uses: 1278
"C\000" # Uses: 1200
"\275\343\377\377" # Uses: 1227
"\377\377\376\311" # Uses: 1165
"\377\377\377\377\377\377\377:" # Uses: 1194
"\000\000\371\000" # Uses: 1143
"\000\000\000\000\000\000\000\016" # Uses: 1097
"VUUUUUU\005" # Uses: 1184
"\377\377\377\377\377\377\377\017" # Uses: 1147
"\031\000" # Uses: 1163
"\336\000" # Uses: 1226
"\000\000\000\000\000\000\000\010" # Uses: 1187
"\377\377\377\375" # Uses: 1165
"\377\377\377\377\377\377\377>" # Uses: 1195
"\000\000\000\016" # Uses: 1155
"UUUUUUU\005" # Uses: 1115
"A\000\000\000\000\000\000\000" # Uses: 1052
"\001\000\000\010" # Uses: 1015
"\223$I\222$I\222\004" # Uses: 1060
"\022\000" # Uses: 959
"\001\000\000\000\000\000\000\023" # Uses: 955
"\001\000\000\362" # Uses: 962
"\377\000" # Uses: 916
"\000T" # Uses: 870
"\377\377\377V" # Uses: 886
"\000\000\000\000\000\000\000\200" # Uses: 868
"\032\000\000\000" # Uses: 829
"\000\000\207U" # Uses: 899
"\000M" # Uses: 867
"\000\006" # Uses: 855
"\033\000\000\000" # Uses: 817
"\000\371\007\307" # Uses: 774
"\001\000\000\000\000\000\005{" # Uses: 761
"\002\000\000\000\000\000\000\000" # Uses: 772
"\036\000" # Uses: 723
"^\000\000\000" # Uses: 755
"\001\000\000\000\000\000\000\015" # Uses: 721
"\001\000\000\000\000\000\000 " # Uses: 746
"\000\003" # Uses: 715
"\376\377\370\000" # Uses: 677
"\000\000\000\000\000\000\000\247" # Uses: 729
"\001\017" # Uses: 768
"\201\000\000\000\000\000\000\003" # Uses: 675
"\026\000\300\377" # Uses: 666
"TUUUUUU\005" # Uses: 617
"\000\000\000\376" # Uses: 593
"\000\\" # Uses: 597
"\010\000\000\000\000\000\000\000" # Uses: 560
"\000\001\000\000" # Uses: 565
"G\000\000\000\000\000\000\000" # Uses: 533
"\343\000" # Uses: 582
"\031\000\000\000\000\000\000\000" # Uses: 522
"\001\000\000\000\000\000\001\260" # Uses: 551
"\377\377\377\377\377\377\377\277" # Uses: 491
"\000\000\000\026" # Uses: 508
"\377\377\377\014" # Uses: 520
"E\000\000\000\000\000\000\000" # Uses: 477
"\374\001\000\000\000\000\000\000" # Uses: 465
"\010\000" # Uses: 471
"J\001\000\000\000\000\000\000" # Uses: 476
"\001\000\000\000\000\000\000\032" # Uses: 392
"\001\002" # Uses: 393
"\001\000\000\376" # Uses: 401
"\000\000\000\002" # Uses: 407
"*\000" # Uses: 292
"-\000\000\000\000\000\000\000" # Uses: 333
"\005\000" # Uses: 340
"\020\000\000\000\000\000\000\000" # Uses: 188
"\000;" # Uses: 176
"\370\377\377\377\377\377\377\177" # Uses: 175
":\005\000\000\000\000\000\000" # Uses: 150
"\001\000\000\000\000\000\000=" # Uses: 47
"\356\000\000\000" # Uses: 21
###### End of recommended dictionary. ######
Done 1735085 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.GBjJJixWqR corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.uAQwqCS8OG corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
";;;;;;;;;;;;;av\001\000ate\377\000\000\001\003GET\000\017wgw\000\000\000\000\000\000\000\000\000\000" # Uses: 309
"\377\007" # Uses: 305
"\377\377\377\377\377\377\0009" # Uses: 274
"\005\000\007\000\000" # Uses: 283
"\017\000" # Uses: 279
"\377\377\377\377\377 \360\036" # Uses: 283
"\022\000\000\000\000\000\000\000" # Uses: 290
"\201\000" # Uses: 272
"\000\000\000\000\000\000\000\007" # Uses: 274
"retry-after" # Uses: 269
"0\000\000\000" # Uses: 262
"\365K\322\377" # Uses: 216
"\376\377\377\245" # Uses: 296
"\001\000\000\324" # Uses: 262
"a\000" # Uses: 263
"\001\000\000\000\000\037\024d" # Uses: 255
"\001/\011\037M" # Uses: 229
"\032\000\000\000" # Uses: 235
"\030\030 g=hh\005" # Uses: 239
"\340\377\377\377\377\377\377\377" # Uses: 254
"\001\000\000\000\000\000\000\001" # Uses: 247
"\016\000" # Uses: 244
"\377\377\377h" # Uses: 238
"\377\377\377\377\377\377\377\005" # Uses: 219
"\000\000\000\000\000\000\000\030" # Uses: 240
"\005\005\005\005\015" # Uses: 203
"\011\011\000\011\010\000\377A\011" # Uses: 220
"\377\377\377\377\377\377\377\000" # Uses: 209
"\005\370\005\005\005" # Uses: 221
"\377\377\377\275" # Uses: 209
"\377\377\377\377\377\377\377\020" # Uses: 186
"\001\000\000\001" # Uses: 206
"\377\377\377\377\377\377\377[" # Uses: 213
"\251\252\252\252\252\252\252\002" # Uses: 169
"\377\377\377\011" # Uses: 164
"\000\000\000\001" # Uses: 173
"\005\005\005\005\000" # Uses: 178
")\000\000\000\000\000\000\000" # Uses: 188
"\377\377\377\177" # Uses: 165
"\000M" # Uses: 184
"\006\006\006\006\026\006" # Uses: 166
"\377\377\377\021" # Uses: 126
"\377\000\000\000" # Uses: 153
"\005\005\377\377\377" # Uses: 143
"\000\314" # Uses: 139
"\231\000\000\000\000\000\000\000" # Uses: 142
"\016\000\000\000\000\000\000\000" # Uses: 147
"Cookie" # Uses: 128
":method" # Uses: 141
"content-disposition" # Uses: 129
"\020\000\000\000\000\000\000\000" # Uses: 106
"yt\017\000\000\000\000\000" # Uses: 97
"\036\000\000\000\000\000\000\000" # Uses: 100
"accept" # Uses: 94
"t\000\000\000\000\000\000\000" # Uses: 95
"O\000\000\000" # Uses: 100
"\000\000\000\000\000\000\000\017" # Uses: 82
"\010\010\010\010\010\010\010\377" # Uses: 89
"\000\000\000\000\000\000\000\020" # Uses: 62
"7\000\000\000\000\000\000\000" # Uses: 82
"\005\005\377\010\010" # Uses: 47
"\377\377\377\377\377\377\377\017" # Uses: 76
"\377\377\377~" # Uses: 56
"~\000\000\000" # Uses: 65
"\257\003" # Uses: 61
"\001\037" # Uses: 60
"\001\000\000T" # Uses: 63
"\001\000\000\000\000\000\000\012" # Uses: 46
"\000\000\000\020" # Uses: 40
"\000\000c\000\000\000\000\000\000\000\000\000\000\000\000z\000\000\000" # Uses: 37
"\346\000\000\000" # Uses: 34
"\243\377\377\377" # Uses: 35
"?\000\000\000\000\000\000\000" # Uses: 41
"\000\000\000\015" # Uses: 17
"\001\000\000\032" # Uses: 11
"\030\000\000\000\000\000\000\000" # Uses: 20
"0\000" # Uses: 14
"\022\000\000\000" # Uses: 1
###### End of recommended dictionary. ######
Done 1554534 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.uAQwqCS8OG corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.GqEg9yuxz9 corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\377_\341" # Uses: 770
"\001\000\000\000\000\000\000\010" # Uses: 818
"\217\000\000\000\000\000\000\000" # Uses: 783
"\002\000" # Uses: 786
"\355\220\221\000" # Uses: 768
"\377\377\377\377\377\377\377\021" # Uses: 725
"\000\000\000\000\000\000\000\002" # Uses: 771
"\001d\377\273" # Uses: 785
"\000\027\377\364" # Uses: 749
"w\376\377\000" # Uses: 729
")\005\000\000" # Uses: 747
"\377\377\377\377\377\377\000\260" # Uses: 694
"\000\000\000\000\000\000\000\205" # Uses: 710
"\011\000\000\000" # Uses: 787
"y\000\000\000\000\000\000\000" # Uses: 688
"\005\000\000\000" # Uses: 713
"\334\001" # Uses: 668
"\010e" # Uses: 738
"\000\000\000\000\000\000\000\013" # Uses: 685
"\001\000\000\000\000\000\020x" # Uses: 700
"\377\007\377^" # Uses: 654
"\001\000\001w" # Uses: 717
"\332\005" # Uses: 609
"7\253" # Uses: 636
"\276\011\016\000" # Uses: 599
"\346\000\000\000\000\000\000\000" # Uses: 626
"\001\000\000\000\000\000\001 " # Uses: 646
"\023\000" # Uses: 609
"\001\000\000\000\000\000\000\034" # Uses: 612
"\377\000\003\033" # Uses: 600
"\000\000\000\000\000\000\000\354" # Uses: 571
"\245\000\000\000\000\000\000\000" # Uses: 558
"\001z\377\336" # Uses: 549
"\177^\003\000\000\000\000\000" # Uses: 504
"\377\377\377\005" # Uses: 540
"\377\377\377\377\377\377\377\027" # Uses: 488
"\000x\377\242" # Uses: 510
"\377nd\020" # Uses: 528
"0\032\\\006\225*\000\000" # Uses: 494
"\001\000" # Uses: 477
"\377\377" # Uses: 440
"\000\000\000\000\000\000\000\020" # Uses: 472
"\377\005" # Uses: 492
"\302\000\000\000" # Uses: 456
"i\000\000\000\000\000\000\000" # Uses: 438
"\377\377\377\377\377\377\377\002" # Uses: 426
"\377\377\377\377\377\377\377\015" # Uses: 451
"X\000\000\000\000\000\000\000" # Uses: 389
"\001\020\005\354" # Uses: 402
"\177\000\000\000\000\000\000\000" # Uses: 379
"\347\002\001\000" # Uses: 402
"\001\004\010~" # Uses: 350
"\377\377\377\021" # Uses: 370
"_\000\000\000\000\000\000\000" # Uses: 332
"\001\336" # Uses: 332
"\220\002\000\000" # Uses: 332
"\024'" # Uses: 302
"\000\003\377y" # Uses: 289
"\325n" # Uses: 269
"I}" # Uses: 273
"\000\000\001\226" # Uses: 270
"\375\005\000\000" # Uses: 257
"\013\002" # Uses: 283
"\001\000\000\000\000\000\000{" # Uses: 249
"s\377\000\000" # Uses: 276
"\037\000\000\000\000\000\000\000" # Uses: 257
"\377\377\377\377\377\377\3773" # Uses: 229
"\377\352\353\352" # Uses: 235
"\000\003\002s" # Uses: 207
"\212\001" # Uses: 230
"\001\000\004\341" # Uses: 180
"\003\343" # Uses: 156
"\000\000\000\007" # Uses: 172
"\377\377\377\377\377\377\000\000" # Uses: 120
"\016\000" # Uses: 75
"\377\377\377\377\377\377\377\306" # Uses: 51
"\372\000\005\000" # Uses: 42
"\002\000\000\000\000\000\000\000" # Uses: 7
###### End of recommended dictionary. ######
Done 1527286 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.GqEg9yuxz9 corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.0QBBNQMymO corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\377!\000\000" # Uses: 274
"\001\000\000\000\000\000\000Y" # Uses: 285
"\023S" # Uses: 274
"\000\000\000\001" # Uses: 248
"\000\000\000\000\000\000-\276" # Uses: 240
"\001\000\000\000\000\000\000\031" # Uses: 253
">\000\000\000\000\000\000\000" # Uses: 255
"\2501" # Uses: 236
"\377\017" # Uses: 228
"\005UUUUUUU" # Uses: 238
"\012\252\252\252\252\252\252\252" # Uses: 240
"\377\377\377\377\377\377\377\200" # Uses: 253
"\373\000\000\000\000\000\000\000" # Uses: 241
"\0022" # Uses: 214
"\024\263-\322\310)\000\000" # Uses: 206
"1\000\000\000\000\000\000\000" # Uses: 224
"\215\037\000\000" # Uses: 217
"\253\252\252\252\252\252\252\012" # Uses: 218
"\252\252\252\252\252\252\252\002" # Uses: 200
"\276\001\000\000\000\000\000\000" # Uses: 195
"\001\000\000\000\000\000\000\020" # Uses: 216
"N.\000\000" # Uses: 187
"\222\000\000\000\000\000\000\000" # Uses: 197
"w\000\000\000\000\000\000\000" # Uses: 180
"\001\000\000\000\000\000\000\201" # Uses: 185
"\000\000\000\000\000\000-/" # Uses: 183
"\"j" # Uses: 165
"z\000\000\000\000\000\000\000" # Uses: 159
"\377\377\377\377\377\377\377j" # Uses: 170
"\000\000\000\000\000\000\001\010" # Uses: 181
"\374'\000\000" # Uses: 165
"\001\000\000\000\000\000\002\257" # Uses: 145
"\000\026" # Uses: 156
"\204\203\000\000" # Uses: 150
"\000\000\000\000\000\000\000\010" # Uses: 129
"\032-\000\000" # Uses: 154
"\030\000\000\000\000\000\000\000" # Uses: 129
"\031\000\000\000\000\000\000\000" # Uses: 139
"\225&" # Uses: 156
"\001\273" # Uses: 137
"\001\000\000\000\000\000\0165" # Uses: 130
"T\014\000\000" # Uses: 134
"\231*" # Uses: 111
"\012\000" # Uses: 140
"\377\377\377\377\377\377\000\003" # Uses: 123
"\036\000\000\000\000\000\000\000" # Uses: 123
"\000\000\000$" # Uses: 116
"\000\000\000\000\000\000\000!" # Uses: 84
"-\274" # Uses: 97
"\001\000\000\000\000\000\000S" # Uses: 107
"\010\000\000\000\000\000\000\000" # Uses: 110
"\001\000\000\000\000\000\000}" # Uses: 81
"\377\377\377\022" # Uses: 69
"\001\000\000\000\000\000\001\000" # Uses: 84
"\000\000\000\000\000\000\002\336" # Uses: 73
",\000\000\000\000\000\000\000" # Uses: 67
"\001\000\000\000\000\000\000\215" # Uses: 53
"\000\000\003\360" # Uses: 58
"\000\000\000\000\000\000\000\005" # Uses: 52
"\025\000\000\000" # Uses: 43
"\377\377&\036" # Uses: 40
"\000\005" # Uses: 41
"\377\377\377\377\377\377\000(" # Uses: 52
"\000\000\000\000\000\000\000Z" # Uses: 52
"\377\377\377\003" # Uses: 39
"\002\232" # Uses: 47
"\000+" # Uses: 42
"J\000\000\000\000\000\000\000" # Uses: 27
"\377\377\377\377\377\377\001\036" # Uses: 29
"\377\377\023x" # Uses: 23
"\001\000\000\000\000\000*\374" # Uses: 27
"/\003" # Uses: 33
"j\007\000\000" # Uses: 19
"\370\017\000\000\000\000\000\000" # Uses: 13
"\377\377\377\377\377\377\377r" # Uses: 12
"\000\000\022E" # Uses: 8
"\377\377\377\377\377\377\377_" # Uses: 4
"\001\000\000\023" # Uses: 1
###### End of recommended dictionary. ######
Done 2352178 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.0QBBNQMymO corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.a4SgreTsGY corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#15640021	REDUCE cov: 134 ft: 573 corp: 161/15270b lim: 4096 exec/s: 142182 rss: 42Mb L: 170/1336 MS: 4 PersAutoDict-CrossOver-ChangeBit-EraseBytes- DE: "\011\000"-
#15681022	REDUCE cov: 134 ft: 573 corp: 161/15266b lim: 4096 exec/s: 141270 rss: 42Mb L: 114/1336 MS: 1 EraseBytes-
#15722087	REDUCE cov: 134 ft: 573 corp: 161/15265b lim: 4096 exec/s: 141640 rss: 42Mb L: 31/1336 MS: 5 ChangeBit-InsertByte-CrossOver-ChangeASCIIInt-EraseBytes-
#15870155	REDUCE cov: 134 ft: 573 corp: 161/15264b lim: 4096 exec/s: 141697 rss: 42Mb L: 169/1336 MS: 3 ChangeBinInt-CMP-EraseBytes- DE: "\002\000\000\000\000\000\000\000"-
#15894198	REDUCE cov: 134 ft: 573 corp: 161/15226b lim: 4096 exec/s: 141912 rss: 42Mb L: 460/1336 MS: 3 EraseBytes-InsertRepeatedBytes-CopyPart-
#16185930	REDUCE cov: 134 ft: 573 corp: 161/15218b lim: 4096 exec/s: 141981 rss: 42Mb L: 64/1336 MS: 2 EraseBytes-CrossOver-
#16279502	REDUCE cov: 134 ft: 573 corp: 161/15214b lim: 4096 exec/s: 142802 rss: 42Mb L: 60/1336 MS: 2 ShuffleBytes-EraseBytes-
#16356414	REDUCE cov: 134 ft: 573 corp: 161/15213b lim: 4096 exec/s: 142229 rss: 42Mb L: 30/1336 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\000"-
#16362684	REDUCE cov: 134 ft: 573 corp: 161/15191b lim: 4096 exec/s: 142284 rss: 42Mb L: 529/1336 MS: 5 ShuffleBytes-CopyPart-ChangeByte-PersAutoDict-EraseBytes- DE: "\001\000"-
#16536520	REDUCE cov: 134 ft: 573 corp: 161/15188b lim: 4096 exec/s: 142556 rss: 42Mb L: 166/1336 MS: 1 EraseBytes-
#16574254	REDUCE cov: 134 ft: 573 corp: 161/15180b lim: 4096 exec/s: 142881 rss: 42Mb L: 160/1336 MS: 4 ChangeASCIIInt-EraseBytes-ChangeASCIIInt-CrossOver-
#16697905	REDUCE cov: 134 ft: 573 corp: 161/15179b lim: 4096 exec/s: 142717 rss: 42Mb L: 528/1336 MS: 1 EraseBytes-
#16777216	pulse  cov: 134 ft: 573 corp: 161/15179b lim: 4096 exec/s: 143395 rss: 42Mb
#16895382	REDUCE cov: 134 ft: 573 corp: 161/15175b lim: 4096 exec/s: 143181 rss: 42Mb L: 47/1336 MS: 2 CrossOver-EraseBytes-
#17145098	REDUCE cov: 134 ft: 573 corp: 161/15170b lim: 4096 exec/s: 142875 rss: 42Mb L: 109/1336 MS: 1 EraseBytes-
#17230754	REDUCE cov: 134 ft: 573 corp: 161/15168b lim: 4096 exec/s: 143589 rss: 42Mb L: 1334/1334 MS: 1 EraseBytes-
#17253355	REDUCE cov: 134 ft: 573 corp: 161/15158b lim: 4096 exec/s: 143777 rss: 42Mb L: 226/1334 MS: 1 EraseBytes-
#17271290	DONE   cov: 134 ft: 573 corp: 161/15158b lim: 4096 exec/s: 142737 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\002" # Uses: 29491
"\021\000\000\000\000\000\000\000" # Uses: 29745
"\377\377\377\377" # Uses: 30773
"\377\002" # Uses: 31034
"\001\000\000\000" # Uses: 30570
"\000\000\000\000\000\000\000\010" # Uses: 29750
"\001\000\000\000\000\000\000\013" # Uses: 29648
"\377\377" # Uses: 31179
"\000\000\000\030" # Uses: 30613
"\000\000\000\003" # Uses: 30287
"\001\000" # Uses: 30780
"\377\377\377\377\377\377\377\377" # Uses: 29351
"\377\377\377\377\377\377\245\337" # Uses: 29482
"\3770" # Uses: 30794
"\001\000\000\000\000\000\000\001" # Uses: 29390
"\000\000\377\277" # Uses: 30230
"\003\000" # Uses: 30735
"\000\000\000\000\000\000\000\000" # Uses: 28976
"\222\000\000\000" # Uses: 29831
"(\266\000\000\000\000\000\000" # Uses: 28837
"\001\000\000\001" # Uses: 29574
"\023\000" # Uses: 30231
"D\000\000\000\000\000\000\000" # Uses: 28940
"\006\000\000\000\000\000\000\000" # Uses: 28854
"\000\000\000\000" # Uses: 29829
"\000\006" # Uses: 30089
"\000\000\000\000\000\000\000\002" # Uses: 28547
"\000\000\000\000\000\000\000\003" # Uses: 28216
"\004\000\000\000" # Uses: 29262
"\000\000\000\000\000\000\000\005" # Uses: 27968
"\001{" # Uses: 29768
"\001\000\002/" # Uses: 29380
"\000\000\000\000\000\000\0022" # Uses: 27553
"\001\000\000\000\000\000\000\003" # Uses: 27849
"\377\377\377\377\377\377\377\000" # Uses: 27793
"\000/" # Uses: 29170
"\011\000" # Uses: 28999
"\001\000\000\000\000\001\006\000" # Uses: 27364
"\377\377\377\377\377\377\377\006" # Uses: 27264
"\031\000" # Uses: 27972
"\002\000\000\000\000\000\000\000" # Uses: 25981
"\034\000\000\000\000\000\000\000" # Uses: 25392
"\377\020" # Uses: 26538
"\017\000" # Uses: 26650
"\014\000" # Uses: 26415
"\036\000\000\000\000\000\000\000" # Uses: 23662
"\001\000\000\000\000\000\000\037" # Uses: 22861
"\027\000\000\000" # Uses: 22717
"\005\000\000\000\000\000\000\000" # Uses: 20884
"\000\035" # Uses: 21535
"\000\000\000z" # Uses: 21028
"\377\010" # Uses: 18384
"\007\000\000\000\000\000\000\000" # Uses: 15425
"\022\000\000\000" # Uses: 11018
"\001\000\000\000\000\000\000\000" # Uses: 9396
"\003\000\000\000" # Uses: 7588
"/\000\000\000" # Uses: 7484
"\000\000" # Uses: 5578
"\001\000\000\000\000\000\000\004" # Uses: 3616
###### End of recommended dictionary. ######
Done 17271290 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.a4SgreTsGY corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.kEXufsSdJa corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"\012\000\000\000" # Uses: 336
"cohenticate" # Uses: 330
"cofthenti" # Uses: 323
"sC\303\310" # Uses: 325
"proxuay-thenti%ate" # Uses: 329
"conlenalu" # Uses: 318
"pent" # Uses: 320
"\014\000\000\000\000\000\000\000" # Uses: 335
"\305\000\000\000\000\000\000\000" # Uses: 282
"c|nlength" # Uses: 273
"bonnticate" # Uses: 293
"\377\377" # Uses: 304
"cotpteaic" # Uses: 300
"K\000\000\000\000\000\000\000" # Uses: 300
"\003\000\000\000" # Uses: 315
"\233\376\377\377" # Uses: 292
"pict" # Uses: 273
"pnt-l~enfth" # Uses: 281
"\024\000\000\000" # Uses: 254
"\377\377\377\377\377\377\377\012" # Uses: 284
"conten" # Uses: 287
"\001\000\000\003" # Uses: 278
"co" # Uses: 291
"\376\377\377\221" # Uses: 258
"ptpte" # Uses: 262
"\377\377\377\177" # Uses: 258
"secto-opie" # Uses: 232
"coete" # Uses: 242
"tec" # Uses: 223
"\000\000" # Uses: 247
"ptqte" # Uses: 211
"\252\252\252\252\252\252\252\012" # Uses: 235
"coeth" # Uses: 210
"ohefticate" # Uses: 207
"1\001" # Uses: 212
"\012\252\252\252\252\252\252\252" # Uses: 188
"\000\000\000\007" # Uses: 213
"\027\000\000\000\000\000\000\000" # Uses: 182
"ate" # Uses: 214
"\000\000\000\002" # Uses: 181
"cate" # Uses: 180
"coh" # Uses: 160
"\377\377\377\377\377\377\3772" # Uses: 158
"\000\004" # Uses: 176
"uic" # Uses: 187
"icate" # Uses: 168
"\376\377\377\201" # Uses: 160
"contenth-tfnle" # Uses: 131
"\226\001\000\000" # Uses: 158
"c|nl" # Uses: 145
"ec" # Uses: 128
"proxyte" # Uses: 138
"|e" # Uses: 148
"co%" # Uses: 133
"\377\003" # Uses: 122
"conlengt" # Uses: 117
"\377\377\377\377\377\377\377y" # Uses: 115
"cace" # Uses: 105
"proxy" # Uses: 97
"q\000\000\000" # Uses: 85
"coi" # Uses: 78
"c|n" # Uses: 73
"M\000\000\000\000\000\000\000" # Uses: 65
"coicate" # Uses: 69
"prote" # Uses: 63
"cohc" # Uses: 65
"\376\377\377V" # Uses: 67
"uicatte" # Uses: 57
"\377\004" # Uses: 52
"qge" # Uses: 38
"pte" # Uses: 43
"pr" # Uses: 36
"proxi-authenticaue" # Uses: 32
"penti" # Uses: 28
"ca" # Uses: 21
"qe" # Uses: 7
"\000\000\000\375" # Uses: 8
"\000\000\000\005" # Uses: 4
###### End of recommended dictionary. ######
Done 1267654 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.kEXufsSdJa corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.hT3ctp2MU8 corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"caio,/" # Uses: 1387
"\000\000\000\000\000\000\000\010" # Uses: 1288
"\377\377\377\377\377\377\3771" # Uses: 1244
"\377\377\377\377\377\377\377\026" # Uses: 1222
"caimn:" # Uses: 1329
"\2030" # Uses: 1342
"p\027" # Uses: 1290
"11\024" # Uses: 1267
"-\001" # Uses: 1236
"caion@" # Uses: 1211
"\001\000\001U" # Uses: 1286
"htt?key=\3442" # Uses: 1222
"#aion:" # Uses: 1189
"\000\000\000\003" # Uses: 1226
"&http\377\377\377\377\377\377\377\377\334\346/b\232&\274\344\366HP/oati\327`on:" # Uses: 1054
"0L" # Uses: 1139
"12io}" # Uses: 1090
"c\235ionz" # Uses: 1137
"\010!p\005" # Uses: 1086
"\002," # Uses: 1075
"5\001" # Uses: 1087
"\000." # Uses: 1056
"UUUUUUU\005" # Uses: 1043
"\004\000\000\000" # Uses: 1054
"1: yz" # Uses: 1000
"1.1 :TtPB:\347y" # Uses: 1004
"cn at:" # Uses: 970
"\013Lion: \013L&\377\377\377\377ionssssssssssssssssssssssssssssssssssssqssssssssss" # Uses: 779
"\213aion:" # Uses: 1000
"\377\377\377\377\377\377\3777" # Uses: 926
"\377\377\377\003" # Uses: 904
"caion1" # Uses: 910
"\001-" # Uses: 979
"http://foo/barControl:" # Uses: 896
"\000\000\000\000\000\000\000\004" # Uses: 913
"ca\002-io" # Uses: 913
"D0" # Uses: 848
"ca\237\220\221\305" # Uses: 892
"\376\377\377\377\377\377\377\003" # Uses: 810
"n:" # Uses: 769
"-\001\000\000" # Uses: 797
"-[\362q" # Uses: 744
"ca" # Uses: 737
"13" # Uses: 688
"\002-" # Uses: 650
"2\000\000\000\000\000\000\000" # Uses: 677
"qttp\366\374" # Uses: 650
"c4\001on:" # Uses: 692
"ca\240on:" # Uses: 615
"\377\377\377\377\377\377\013\006" # Uses: 594
"\013L&\377\377\377\377+oj: http:/ar?z*ey=\344wntghM" # Uses: 538
"\006\006\006\006\006\006" # Uses: 570
"caron:" # Uses: 554
"at" # Uses: 509
"q\215\216\020" # Uses: 503
"ee" # Uses: 494
"\3345\005" # Uses: 522
"\201l" # Uses: 545
"cai<n:" # Uses: 456
"\3342\005" # Uses: 427
"\377\377\377\377\377\377\377\271" # Uses: 441
"\001\002" # Uses: 368
"\334\024\005" # Uses: 382
"2nection:" # Uses: 363
"g13" # Uses: 273
"%ttp\366\374" # Uses: 302
"\377\377\377\004" # Uses: 193
"caiom:" # Uses: 138
"\002\377\377\377\377\377\377\377" # Uses: 143
"\377\377\001Z" # Uses: 140
"caio\377:" # Uses: 131
"~ttp\366\374" # Uses: 144
"\377\377\002\220" # Uses: 149
"\001/" # Uses: 115
"16" # Uses: 36
"\\0" # Uses: 36
"\377\377\377\377\377\377\377\204" # Uses: 27
"http\362\374" # Uses: 6
###### End of recommended dictionary. ######
Done 3024244 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.hT3ctp2MU8 corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.ptPDCQkTfs corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"00*" # Uses: 1408
"\220\205\233\027" # Uses: 1397
"\234\376\377\377" # Uses: 1329
"\367\224\211\225" # Uses: 1371
"\000\000\000\000\000\000\000\004" # Uses: 1279
"\027\247\302\327" # Uses: 1298
"\377\377\377\377\377\377\000\030" # Uses: 1274
"F\222\034\230" # Uses: 1241
"981.1&1JJJ1" # Uses: 1275
"\000\000\000\000\000\000\000\027" # Uses: 1146
"\004\000" # Uses: 1149
"\332\345\3705" # Uses: 1190
"\002\000\000\000" # Uses: 1104
"\011\000\000\000" # Uses: 1098
"\377\377\377\006" # Uses: 1140
"\031X:l" # Uses: 1098
"\222e\022\345" # Uses: 1088
"\377\377\377\377\377\377\3774" # Uses: 1109
"p\270\2523" # Uses: 987
"\377\377\377\377\377\377\377\000" # Uses: 1003
"\256 1" # Uses: 977
"PoE\253" # Uses: 1082
"3\3364K" # Uses: 990
"\303\001\000\000\000\000\000\000" # Uses: 943
"\000\000\000\001" # Uses: 986
"\333\345\3705" # Uses: 931
"\023\000\000\000" # Uses: 925
"\276!C\266" # Uses: 947
"\377\377\377\001" # Uses: 919
"\012\000\000\000\000\000\000\000" # Uses: 928
"\243\222\213\025" # Uses: 915
"\377\377\377\234" # Uses: 929
"\005UUUUUUU" # Uses: 885
"2 \241\377\250y" # Uses: 966
"X\360\001\214" # Uses: 987
"\210\000\000\000\000\000\000\000" # Uses: 924
"\377\377\377\377\377\377\377\005" # Uses: 834
"\253\366\351s" # Uses: 821
"\377\021" # Uses: 745
"V\322\350\204" # Uses: 695
"\017\000\000\000\000\000\000\000" # Uses: 703
"\377\377\377\377\377\002O0" # Uses: 657
"HTTP/1s10" # Uses: 608
"\270\012\356$" # Uses: 652
"\377\377\377\377\377\377?\000" # Uses: 684
"b\202sK" # Uses: 677
"981.1 103 E" # Uses: 634
"\000\000\000\006" # Uses: 605
"\001\022" # Uses: 640
"\001\000\000\000\000\000\000\010" # Uses: 559
".\030B\222" # Uses: 552
"\322~n" # Uses: 524
"\377\377\377\377\377\377\377?" # Uses: 511
"-929\001\037\003HTTPdTtion:" # Uses: 424
"sui\027" # Uses: 466
"`\264T\312" # Uses: 408
"\3360@V" # Uses: 414
"\350\003\006\215" # Uses: 377
"\2675\365\345" # Uses: 410
"\262,Y\354" # Uses: 335
"\003\377\377\377\377\377\377\377" # Uses: 365
"\316\\v\370" # Uses: 321
"~\377\377\377\377\377\377\377" # Uses: 273
"\225\241\330E" # Uses: 244
"\000\000\000\000\000\000\000'" # Uses: 232
"\264\232\337\247" # Uses: 258
"\030\343y\013" # Uses: 216
"TUUUUUU\005" # Uses: 238
"u\373\030\362" # Uses: 196
"\220e\022\345 0" # Uses: 140
"2 y" # Uses: 108
"d\000\000\000\000\000\000\000" # Uses: 72
"\377\377\377\377\377\377\377t" # Uses: 76
"\377\377\377\377\377\377\017\002" # Uses: 48
"tinue" # Uses: 47
"\001\000\000\003" # Uses: 42
"\322~~" # Uses: 18
"j\371\213\321" # Uses: 30
###### End of recommended dictionary. ######
Done 1937012 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.ptPDCQkTfs corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.O6ghrjYYhw corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000" # Uses: 48852
"\377\377\377\377" # Uses: 49042
"\000\000\000\000\000\000\000\001" # Uses: 48553
"\021\000\000\000\000\000\000\000" # Uses: 48859
"\005\000\000\000\000\000\000\000" # Uses: 48775
"\000\000\000\000\000\000\000\000" # Uses: 48659
"\001\000" # Uses: 48673
"\377\377\377\377\377\377\377\007" # Uses: 48693
"\002\000\000\000\000\000\000\000" # Uses: 48279
"\376\000\000\000\000\000\000\000" # Uses: 48574
"\004\000\000\000\000\000\000\000" # Uses: 48791
"\015\000\000\000\000\000\000\000" # Uses: 48995
"\000\000\000\000\000\000\000." # Uses: 48433
"\003\000\000\000" # Uses: 49473
"\001\000\000\000\000\000\000\002" # Uses: 48567
"\377\377\377\002" # Uses: 48871
",\000\000\000\000\000\000\000" # Uses: 48323
"\001\000\000\000\000\000\000r" # Uses: 48326
"\007\000\000\000\000\000\000\000" # Uses: 48491
"\377\377\377\236" # Uses: 48374
"chromiud.org" # Uses: 47056
"\377\377\377\010" # Uses: 48970
"\001\005" # Uses: 48283
"\377\377\377\377\377\377\377!" # Uses: 48087
"\001\000\000\000\000\000\000\377" # Uses: 48219
"\001\000\000b" # Uses: 48722
"\"\000" # Uses: 48146
"\000\000\000\000\000\000\000\002" # Uses: 47325
"\235\377\377\377" # Uses: 48101
"\000\002\000\003\000\000\000\210\001\210\000\007" # Uses: 46533
"d\377\377\377" # Uses: 47861
"\263\377\377\377" # Uses: 47826
"!\000\000\000\000\000\000\000" # Uses: 47342
"3\000\000\000\000\000\000\000" # Uses: 47231
"\000m" # Uses: 47724
"\377\377\377\245" # Uses: 47215
"chromium.org" # Uses: 45671
"\234\377\377\377" # Uses: 47185
"q\377\377\377" # Uses: 47342
"\005\000" # Uses: 47094
"\017\000\000\000\000\000\000\000" # Uses: 46812
"\012\000" # Uses: 47212
"chro\017\000\000\000" # Uses: 46760
"\377\377\377\377\377\377\377\376" # Uses: 46321
"\001\000\000\000\000\000\000X" # Uses: 46528
"\001\000\000\000\000\000\000~" # Uses: 46369
"\377]" # Uses: 47044
"\377\377\377\364" # Uses: 46033
"chromi.m" # Uses: 45660
"e#\000\000\000\000\000\000" # Uses: 45421
"\010\000\000\000\000\000\000\000" # Uses: 44827
"Y\000" # Uses: 43724
"]\000\000\000" # Uses: 44224
"\001\000\000\012" # Uses: 43692
"\000\000\000\010" # Uses: 42950
"ch\226omium" # Uses: 41172
"\377\377\377\235" # Uses: 41152
"\377\377\377\265" # Uses: 41518
"ch\002pg\000\345\000" # Uses: 40625
"\000\000\000\000\000\000\0007" # Uses: 40066
"\013\000\000\000\000\000\000\000" # Uses: 40001
"\001\000\000\000\000\000\000\004" # Uses: 39946
"\001\000\000\000\000\000\000\001" # Uses: 38099
"c\263\377\377\377\0007\000" # Uses: 37320
"\000\000\000\222" # Uses: 37674
"\001\000\000:" # Uses: 37579
"\376\377\377\226" # Uses: 37580
"\227\377\377\377" # Uses: 37422
"\221\377\377\377" # Uses: 35802
"\001?" # Uses: 34416
"\377\377\377\376" # Uses: 31884
"bar" # Uses: 31365
"\010\010o\000" # Uses: 30509
"\213\377\377\377" # Uses: 26604
"\377\377\377\377\377\377\377\000" # Uses: 20955
"\000\000\000\377" # Uses: 16841
"\001\002" # Uses: 1966
"\377\377\377\377\377\377\377\001" # Uses: 141
###### End of recommended dictionary. ######
Done 41257956 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.O6ghrjYYhw corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.BiYRtbK6uZ corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"Se" # Uses: 2264
"\377\377\377\377\377\377\377\033" # Uses: 2008
"'\000\000\000" # Uses: 2143
"\377\377\377\177\000\000\000\000" # Uses: 2064
"Ver+sion" # Uses: 2109
"Seqwenc" # Uses: 2093
"BlocntTV" # Uses: 2077
"\015\314\314\313" # Uses: 2088
"!\000\000\000\000\000\000\000" # Uses: 1973
":o.After" # Uses: 2012
"No.Afte" # Uses: 2032
"mes\357\277\275\357\277\2753d" # Uses: 1869
"_ersion" # Uses: 1869
"\001\001" # Uses: 2033
"BlocntTVersioNolo.Af" # Uses: 1755
"Nollllll" # Uses: 1947
"ContentTyp" # Uses: 1783
"Sequen" # Uses: 1914
"Q\000\000\000\000\000\000\000" # Uses: 1820
"Setuenc@" # Uses: 1801
"\347\377\377\377" # Uses: 1971
"\000\000\001\000" # Uses: 1913
"Setuenc" # Uses: 1860
"\015\000" # Uses: 1919
"message" # Uses: 1770
"\377\377\377'" # Uses: 1715
"\377\377\377\377\377\377\377\254" # Uses: 1640
"\312\314\314\014" # Uses: 1785
"\004\000\000\000\000\000\000\000" # Uses: 1676
"\377\377\377\377\377\377\377\013" # Uses: 1696
"\377\377\377\377\377\377\377\012" # Uses: 1636
"_ersi/n" # Uses: 1642
"\032\000\000\000\000\000\000\000" # Uses: 1577
"NoGmllllllllllllllln" # Uses: 1430
"Setn" # Uses: 1664
"\000\000\000\000\000\000\000\034" # Uses: 1593
"Bo" # Uses: 1636
"\377\377\000\026" # Uses: 1707
"\377\012" # Uses: 1612
"\001\000\000\000\000\000\000j" # Uses: 1538
"\177\377\377\377\377\377\377\377" # Uses: 1488
"\011\000\000\000\000\000\000\000" # Uses: 1423
"\377\377\377\021" # Uses: 1560
"\377\377\377\377\377\377\3774" # Uses: 1333
"Bonyp" # Uses: 1414
"Vers)on" # Uses: 1313
"\001\000*O\311\377\364H" # Uses: 1323
"B!ocntTyp" # Uses: 1299
"\247b\376\311O*\000\000" # Uses: 1277
"Setuen~" # Uses: 1355
"\001\000\000h" # Uses: 1285
"\013\314\314\313" # Uses: 1298
"Sequenc" # Uses: 1242
"\001\006\035-" # Uses: 1311
"8\000\000\000\000\000\000\000" # Uses: 1152
"Nolo.Aft" # Uses: 1106
"\377\377\377\377\377\377\377\022" # Uses: 1148
"\015\314\314\314" # Uses: 1149
"\377\005*i" # Uses: 1082
"\017\000\000\000" # Uses: 1122
"\003\251\253\351" # Uses: 1079
"*\000\000\000\000\000\000\000" # Uses: 901
"\000>" # Uses: 991
"Seq]]Ver" # Uses: 900
"Npe" # Uses: 834
" \213" # Uses: 779
"BlocntTypc" # Uses: 683
"er" # Uses: 687
"\024\000\000\000\000\000\000\000" # Uses: 505
"\023\000\000\000" # Uses: 501
"\001\000\000\000\000\000\000\013" # Uses: 473
"Sequenge" # Uses: 429
"ler" # Uses: 380
"Bloc" # Uses: 254
"ppName" # Uses: 262
"21" # Uses: 180
"!appNase" # Uses: 82
"\000\000\000\014" # Uses: 52
###### End of recommended dictionary. ######
Done 5259243 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.BiYRtbK6uZ corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.tXOk4LnxVc corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#1892357	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 41138 rss: 42Mb L: 96/1600 MS: 3 ChangeBinInt-EraseBytes-CMP- DE: "W\000\000\000\000\000\000\000"-
#1898326	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 41267 rss: 42Mb L: 356/1600 MS: 4 ChangeBit-EraseBytes-InsertByte-CopyPart-
#1989356	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40599 rss: 42Mb L: 352/1600 MS: 5 ChangeByte-CopyPart-ChangeBit-EraseBytes-InsertRepeatedBytes-
#2044163	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40883 rss: 42Mb L: 609/1600 MS: 2 ChangeByte-EraseBytes-
#2097152	pulse  cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 41120 rss: 42Mb
#2106164	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40503 rss: 42Mb L: 334/1600 MS: 1 EraseBytes-
#2107354	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40526 rss: 42Mb L: 333/1600 MS: 5 InsertByte-InsertRepeatedBytes-EraseBytes-CMP-InsertRepeatedBytes- DE: " \000\000\000\000\000\000\000"-
#2117009	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40711 rss: 42Mb L: 289/1600 MS: 5 ChangeByte-InsertByte-ChangeBit-ChangeByte-EraseBytes-
#2235334	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40642 rss: 42Mb L: 408/1600 MS: 5 EraseBytes-InsertRepeatedBytes-EraseBytes-ShuffleBytes-EraseBytes-
#2237876	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40688 rss: 42Mb L: 404/1600 MS: 2 ChangeBit-EraseBytes-
#2247651	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40866 rss: 42Mb L: 288/1600 MS: 5 CMP-ChangeASCIIInt-EraseBytes-PersAutoDict-CrossOver- DE: "\000\000\000\000\000\000\000\013"-"\002[\032ZU*\000\000"-
#2254257	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40986 rss: 42Mb L: 399/1600 MS: 1 EraseBytes-
#2255756	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 41013 rss: 42Mb L: 384/1600 MS: 4 CrossOver-ShuffleBytes-ChangeByte-EraseBytes-
#2341312	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40367 rss: 42Mb L: 150/1600 MS: 1 EraseBytes-
#2345653	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40442 rss: 42Mb L: 133/1600 MS: 1 EraseBytes-
#2353103	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40570 rss: 42Mb L: 112/1600 MS: 5 ChangeByte-PersAutoDict-ChangeByte-CopyPart-EraseBytes- DE: "\360\177\377\377"-
#2355036	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40604 rss: 42Mb L: 108/1600 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\376\377\377\377\377\377\377\007"-
#2357802	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40651 rss: 42Mb L: 105/1600 MS: 1 EraseBytes-
#2358419	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40662 rss: 42Mb L: 103/1600 MS: 2 ShuffleBytes-EraseBytes-
#2368605	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40838 rss: 42Mb L: 99/1600 MS: 1 EraseBytes-
#2384126	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40408 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#2414315	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40920 rss: 42Mb L: 286/1600 MS: 4 InsertByte-EraseBytes-ChangeASCIIInt-PersAutoDict- DE: "uneG"-
#2418360	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40306 rss: 42Mb L: 277/1600 MS: 5 ChangeByte-CrossOver-EraseBytes-InsertRepeatedBytes-CrossOver-
#2419547	REDUCE cov: 187 ft: 586 corp: 95/22Kb lim: 4096 exec/s: 40325 rss: 42Mb L: 261/1600 MS: 2 EraseBytes-CrossOver-
#2428552	REDUCE cov: 187 ft: 586 corp: 95/21Kb lim: 4096 exec/s: 40475 rss: 42Mb L: 192/1600 MS: 5 EraseBytes-PersAutoDict-ChangeByte-ChangeASCIIInt-CMP- DE: "\000\000\000\000\000\000\000\030"-"\377\377\377\377\377\377\377\001"-
#2429494	REDUCE cov: 187 ft: 586 corp: 95/21Kb lim: 4096 exec/s: 40491 rss: 42Mb L: 104/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000*UZ\032\007\261"-
#2461865	REDUCE cov: 187 ft: 586 corp: 95/21Kb lim: 4096 exec/s: 40358 rss: 42Mb L: 98/1600 MS: 1 EraseBytes-
#2497231	REDUCE cov: 187 ft: 586 corp: 95/21Kb lim: 4096 exec/s: 40277 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#3409577	REDUCE cov: 187 ft: 588 corp: 96/21Kb lim: 4096 exec/s: 39190 rss: 42Mb L: 96/1600 MS: 1 ChangeByte-
#3443907	REDUCE cov: 187 ft: 589 corp: 97/22Kb lim: 4096 exec/s: 39135 rss: 42Mb L: 119/1600 MS: 5 EraseBytes-ShuffleBytes-ChangeBit-InsertRepeatedBytes-CopyPart-
#3463055	REDUCE cov: 187 ft: 589 corp: 97/22Kb lim: 4096 exec/s: 38910 rss: 42Mb L: 96/1600 MS: 3 InsertByte-PersAutoDict-EraseBytes- DE: " \000\000\000\000\000\000\000"-
#3642030	REDUCE cov: 187 ft: 590 corp: 98/22Kb lim: 4096 exec/s: 38745 rss: 42Mb L: 106/1600 MS: 5 InsertByte-CopyPart-InsertByte-PersAutoDict-ChangeBit- DE: "\325\251\322gU*\000\000"-
#3927568	REDUCE cov: 187 ft: 590 corp: 98/22Kb lim: 4096 exec/s: 38505 rss: 42Mb L: 96/1600 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: "\001\000\000\000\000\000\000\003"-
#4194304	pulse  cov: 187 ft: 590 corp: 98/22Kb lim: 4096 exec/s: 38479 rss: 42Mb
#4394486	REDUCE cov: 187 ft: 592 corp: 99/23Kb lim: 4096 exec/s: 38212 rss: 42Mb L: 1012/1600 MS: 3 EraseBytes-InsertRepeatedBytes-CrossOver-
#4493378	REDUCE cov: 187 ft: 592 corp: 99/23Kb lim: 4096 exec/s: 38079 rss: 42Mb L: 1004/1600 MS: 2 EraseBytes-InsertRepeatedBytes-
#4598798	DONE   cov: 187 ft: 592 corp: 99/23Kb lim: 4096 exec/s: 38006 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000" # Uses: 11484
"7\000\000\000\000\000\000\000" # Uses: 11270
"\377\377" # Uses: 11481
"\000\000" # Uses: 11347
"\001\002" # Uses: 11461
"\002[\032ZU*\000\000" # Uses: 11282
"\007\000\000\000\000\000\000\000" # Uses: 11259
"\010\377\377\377\377\377\377\377" # Uses: 11428
"\001\000\000\000\000\000\000\001" # Uses: 11335
"\005\000\000\000\000\000\000\000" # Uses: 11479
"\001\000\000\000\000\000\000\003" # Uses: 11088
"uneG" # Uses: 11325
"\000\000\000\000\000\000\000\000" # Uses: 11194
"\004\000\000\000" # Uses: 11020
"\377\377\377\377\377\377\377\037" # Uses: 11159
"\000\000\000\000\000\000\000\017" # Uses: 11034
"\000\000*UZ\0318a" # Uses: 11488
"\377\377\377\377\377\377\377\377" # Uses: 11341
"\000\000*UZ\032\007\261" # Uses: 11293
"\377\377\377\377" # Uses: 11140
"\376\377\377\377\377\377\377\007" # Uses: 11295
"aH\370\340\034\021\301k" # Uses: 11052
"\000\000\000\000" # Uses: 11095
"\036\000\000\000\000\000\000\000" # Uses: 11146
"\000\000\000\000\000\000\000\030" # Uses: 11183
"\377\377\377\377\377\377\377\017" # Uses: 11188
"\014\000\000\000\000\000\000\000" # Uses: 10877
"\013\252\252\252\252\252\252\252" # Uses: 11049
"\325\251\322gU*\000\000" # Uses: 10999
"\004\000\000\000\000\000\000\000" # Uses: 10820
"\010\000\000\000" # Uses: 10043
"\360\177\377\377" # Uses: 10023
"\006\000\000\000\000\000\000\000" # Uses: 9759
"\001\000\000\000\000\000\000\000" # Uses: 9273
"\021\000\000\000\000\000\000\000" # Uses: 8582
"@uth" # Uses: 8511
"W\000\000\000\000\000\000\000" # Uses: 6035
" \000\000\000\000\000\000\000" # Uses: 5632
"\000\000\000\000\000\000\000\013" # Uses: 5345
"\377\377\377\377\377\377\377\001" # Uses: 4900
###### End of recommended dictionary. ######
Done 4598798 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.tXOk4LnxVc corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.XzQ6HDYljC corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#5187001	REDUCE cov: 428 ft: 733 corp: 141/13962b lim: 4096 exec/s: 51356 rss: 42Mb L: 208/1620 MS: 4 ShuffleBytes-ChangeBit-ChangeBit-EraseBytes-
#5223537	REDUCE cov: 428 ft: 733 corp: 141/13959b lim: 4096 exec/s: 51211 rss: 42Mb L: 149/1620 MS: 1 EraseBytes-
#5239705	REDUCE cov: 428 ft: 733 corp: 141/13957b lim: 4096 exec/s: 51369 rss: 42Mb L: 146/1620 MS: 3 CopyPart-ChangeByte-EraseBytes-
#5261581	REDUCE cov: 428 ft: 733 corp: 141/13953b lim: 4096 exec/s: 51584 rss: 42Mb L: 159/1620 MS: 1 EraseBytes-
#5277296	REDUCE cov: 428 ft: 733 corp: 141/13886b lim: 4096 exec/s: 51235 rss: 42Mb L: 1390/1620 MS: 5 ChangeByte-CopyPart-EraseBytes-ChangeBit-CMP- DE: "\015\202\005.\002\377\000\377\377)\377\377\024\376\201\004\201\004\376\376\000\201\002C\003\377\201\000\377\377\377\377\177\304\377\377\377\007\377\377\215\201\377\377\024\000\002\007\201\377,\377\377\377\377,\377\000\201\002\003\201\000\377"-
#5285242	REDUCE cov: 428 ft: 733 corp: 141/13883b lim: 4096 exec/s: 51313 rss: 42Mb L: 90/1620 MS: 1 EraseBytes-
#5303368	REDUCE cov: 428 ft: 733 corp: 141/13875b lim: 4096 exec/s: 51489 rss: 42Mb L: 238/1620 MS: 1 EraseBytes-
#5376565	REDUCE cov: 428 ft: 733 corp: 141/13874b lim: 4096 exec/s: 51205 rss: 42Mb L: 207/1620 MS: 2 CopyPart-EraseBytes-
#5423152	REDUCE cov: 428 ft: 733 corp: 141/13868b lim: 4096 exec/s: 51161 rss: 42Mb L: 383/1620 MS: 2 InsertRepeatedBytes-EraseBytes-
#5440408	REDUCE cov: 428 ft: 733 corp: 141/13861b lim: 4096 exec/s: 51324 rss: 42Mb L: 1383/1620 MS: 1 EraseBytes-
#5455729	REDUCE cov: 428 ft: 733 corp: 141/13858b lim: 4096 exec/s: 50988 rss: 42Mb L: 339/1620 MS: 1 EraseBytes-
#5455890	REDUCE cov: 428 ft: 733 corp: 141/13856b lim: 4096 exec/s: 50989 rss: 42Mb L: 148/1620 MS: 1 EraseBytes-
#5486101	REDUCE cov: 428 ft: 733 corp: 141/13849b lim: 4096 exec/s: 51271 rss: 42Mb L: 200/1620 MS: 1 EraseBytes-
#5571498	REDUCE cov: 428 ft: 733 corp: 141/13848b lim: 4096 exec/s: 51114 rss: 42Mb L: 70/1620 MS: 2 ChangeBinInt-EraseBytes-
#5602156	REDUCE cov: 428 ft: 733 corp: 141/13847b lim: 4096 exec/s: 50928 rss: 42Mb L: 58/1620 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#5609732	REDUCE cov: 428 ft: 733 corp: 141/13841b lim: 4096 exec/s: 50997 rss: 42Mb L: 1398/1620 MS: 1 EraseBytes-
#5614953	REDUCE cov: 428 ft: 733 corp: 141/13840b lim: 4096 exec/s: 51045 rss: 42Mb L: 65/1620 MS: 1 EraseBytes-
#5678392	REDUCE cov: 428 ft: 733 corp: 141/13828b lim: 4096 exec/s: 51156 rss: 42Mb L: 1386/1620 MS: 4 EraseBytes-ChangeByte-PersAutoDict-CopyPart- DE: "\377\017"-
#5720033	REDUCE cov: 428 ft: 733 corp: 141/13825b lim: 4096 exec/s: 51071 rss: 42Mb L: 156/1620 MS: 1 EraseBytes-
#5746944	REDUCE cov: 428 ft: 733 corp: 141/13804b lim: 4096 exec/s: 50857 rss: 42Mb L: 1365/1620 MS: 1 EraseBytes-
#5762687	REDUCE cov: 428 ft: 733 corp: 141/13803b lim: 4096 exec/s: 50997 rss: 42Mb L: 69/1620 MS: 3 ChangeByte-EraseBytes-CopyPart-
#5800864	REDUCE cov: 428 ft: 733 corp: 141/13802b lim: 4096 exec/s: 50884 rss: 42Mb L: 61/1620 MS: 2 ChangeBit-EraseBytes-
#5817055	REDUCE cov: 428 ft: 733 corp: 141/13794b lim: 4096 exec/s: 51026 rss: 42Mb L: 1357/1620 MS: 1 EraseBytes-
#5817342	REDUCE cov: 428 ft: 733 corp: 141/13791b lim: 4096 exec/s: 51029 rss: 42Mb L: 1354/1620 MS: 2 ChangeBit-EraseBytes-
#5872463	REDUCE cov: 428 ft: 733 corp: 141/13790b lim: 4096 exec/s: 51064 rss: 42Mb L: 155/1620 MS: 1 EraseBytes-
#5874425	REDUCE cov: 428 ft: 733 corp: 141/13789b lim: 4096 exec/s: 51081 rss: 42Mb L: 338/1620 MS: 2 PersAutoDict-EraseBytes- DE: "\020\000"-
#5887061	REDUCE cov: 428 ft: 733 corp: 141/13788b lim: 4096 exec/s: 51191 rss: 42Mb L: 148/1620 MS: 1 EraseBytes-
#5964649	REDUCE cov: 428 ft: 733 corp: 141/13786b lim: 4096 exec/s: 50979 rss: 42Mb L: 154/1620 MS: 3 CrossOver-ShuffleBytes-EraseBytes-
#5970915	REDUCE cov: 428 ft: 733 corp: 141/13767b lim: 4096 exec/s: 51033 rss: 42Mb L: 1335/1620 MS: 1 EraseBytes-
#5982381	REDUCE cov: 428 ft: 733 corp: 141/13766b lim: 4096 exec/s: 51131 rss: 42Mb L: 1334/1620 MS: 1 EraseBytes-
#6030743	REDUCE cov: 428 ft: 733 corp: 141/13764b lim: 4096 exec/s: 51107 rss: 42Mb L: 144/1620 MS: 2 ShuffleBytes-EraseBytes-
#6069530	REDUCE cov: 428 ft: 733 corp: 141/13762b lim: 4096 exec/s: 51004 rss: 42Mb L: 67/1620 MS: 2 ChangeByte-EraseBytes-
#6129915	DONE   cov: 428 ft: 733 corp: 141/13762b lim: 4096 exec/s: 50660 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 19069
"\001\005\005\007\031\003\015" # Uses: 17670
"\001\000" # Uses: 18901
"\020\000" # Uses: 19055
"\001\000\002\201\377\000\000\000\000\001\011" # Uses: 16713
"{\377\377\377" # Uses: 18283
" \000\002\000\000\000\000\000vvvvvvvvvvvvvvvvvvvvvvvv" # Uses: 14370
"\005\007\031\003\015\021\005\376\000\000\000\002\377\375\374\374\373" # Uses: 16040
"9s\000\000\000\000\000\000" # Uses: 17256
"\0320\030\006\010+\006\001\005\005\007\031" # Uses: 16571
"%\000\336\336\336\336z^\336\336\336{\377\377\336\002\201\004" # Uses: 15184
"\000\000\000\000\000\000\000\000" # Uses: 16789
"\001\020" # Uses: 17902
"1#0!\006\010+\006\001\005\005\007\031\003\015\025ggggg" # Uses: 14359
"\377\377\377\005" # Uses: 17321
"u\377\377\377" # Uses: 16782
"\377\377\377\000" # Uses: 16435
"\377\377\377\377\377\377\377\002" # Uses: 14740
"\377\177" # Uses: 15353
"\001\000\001\201" # Uses: 14806
"\001\000\000\000" # Uses: 13386
"\344\000\002\000\000,\376\000\377\377\377\377\377{wwww\003v\377\377{\377\377\377\377\377{\377\377\377\377\377\001\000,\276\000\377\377\377\377\377{\377\377\377\377\377{\377\377\377\377\377\020\377\377\377\377\377{\377" # Uses: 9621
"\200\000" # Uses: 13931
"\000\002\000\002\003ww\000\000\000\000\373\377\377\000\377\377\377\001\020\000\373\377\377\177\003\004" # Uses: 11143
"\201\000" # Uses: 13491
"\000\000\000\000\000\000\000\003" # Uses: 12158
"\020\000\000\000\000\000\000\000" # Uses: 12046
"\001\000\001!" # Uses: 12143
"\377\027" # Uses: 12073
"\365(FF!!!!!!!!!!!!!!!!!!\024\376\201\004\201\004\376\201\002\003\207\201\024\376\000\201\002\003\007\201\024\000\201\002\003\207\201\024\376!!!!!!!!!!!!!" # Uses: 8292
"\000\000\000\000" # Uses: 10849
"\011\000\000\000" # Uses: 10543
"\000\000\000\000\000\000\000J" # Uses: 8477
"\177\000\000\000" # Uses: 7543
"\005\007\031\003\015\021\005\376\000\000\000\002\377\375\374\374\373\001\001\000\000\201\377\377\377\377\000\000\000\000\001\011\004\356\373\332{H\366\204\377\377\377\001\000\000\000\377\267\011" # Uses: 5239
"\003\000" # Uses: 4788
"\377\377\377\177" # Uses: 4594
"\011\000" # Uses: 4552
"1g0e\006\010+\006\001\005\005\007\031\003\015Y\377\377\377\377\377\020\377\377\377\377\377\000\377\377\377\377\007\376\000\201\002\003\201\024\002\374\377\375\374\373\020\000\000\000\000\000\000\000\377\377\377\267\011\377\177\011\201[" # Uses: 2981
"\001\000\000\000\000\000\007\333" # Uses: 3911
"\377\017" # Uses: 3286
"\001\012" # Uses: 3091
"\024\376\201\004\201\004\376\201\002\003\207\000\002\201\024\376\000\201\002\003\007\201\024\000\201\002\003\207\201\024\376\000\201\002\003\007\201\024\000\002\003ww\000\000\000\000\373\377\377\000\377\377\377\002www\377\377\000\373\377\377" # Uses: 1439
"\015\202\005.\002\377\000\377\377)\377\377\024\376\201\004\201\004\376\376\000\201\002C\003\377\201\000\377\377\377\377\177\304\377\377\377\007\377\377\215\201\377\377\024\000\002\007\201\377,\377\377\377\377,\377\000\201\002\003\201\000\377" # Uses: 1294
###### End of recommended dictionary. ######
Done 6129915 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.XzQ6HDYljC corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.MNx56BnK01 corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\006\000\000\200" # Uses: 26245
"\013\000\000\240" # Uses: 26203
"\010\000\000\000\000\000\000\000" # Uses: 26059
"u-" # Uses: 26046
"\015\000" # Uses: 26046
"\001\021" # Uses: 26060
"-\000\000\000\000\000\000\000" # Uses: 25676
"\004\005\004\004\021\000\000 \336\255" # Uses: 26113
"\000\000\000\000\000\000\000\032" # Uses: 26142
"\376\372^\3270&\244$0\"" # Uses: 25819
"U\332\006" # Uses: 25996
"\377\001" # Uses: 25783
"\004\336\255\244\012\013\014\005 \000" # Uses: 25898
"de" # Uses: 25814
"\377\377\377\377\377\377\377\014" # Uses: 25473
"\001\000\000\237" # Uses: 25710
"\000\000\000\034" # Uses: 25666
"\377\377\377\377\377\377\3779" # Uses: 25576
"\003com\241\0170\015\202\335" # Uses: 25303
"\026\000\000@" # Uses: 25635
"\004\005\004eee.\0010*" # Uses: 25358
"TS" # Uses: 25122
"\000\000\000\025" # Uses: 25130
"UJ\006" # Uses: 25462
"\365\000\000\000" # Uses: 25002
"E\004\010" # Uses: 24954
"\002\000\000\000\000\000\000\000" # Uses: 25040
"\004\373\373\373 \255\244$0\"" # Uses: 25254
"\000\014" # Uses: 25123
"\001\000\000\016" # Uses: 25011
"me" # Uses: 24533
"\006\023U" # Uses: 24459
"\000\000\000\372" # Uses: 24406
"\000\000\000\000\000\000\000\021" # Uses: 24533
"U-\006" # Uses: 24514
"\241\000\000\013" # Uses: 23703
"n\000\000\000\000\000\000\000" # Uses: 23064
"\003\000\000\200" # Uses: 23152
"\003\000\000\000" # Uses: 23233
"U\004\215" # Uses: 23173
"jp" # Uses: 22951
"\364\377\377\377" # Uses: 22879
"\004\005\004\004\021\000\000\000\000\000" # Uses: 22225
"\377\021" # Uses: 22223
"\004\005\241(0&\377\377\377\"" # Uses: 21972
"\017\000\000\000\000\000\000\000" # Uses: 21958
"U0\006" # Uses: 21934
"d?" # Uses: 21841
"\341\000\000l" # Uses: 22082
"\000\000\000\000\000\000\000Q" # Uses: 21568
"jl" # Uses: 21180
"\022\000" # Uses: 20674
"U$\006" # Uses: 20558
"EEEEE.Fo" # Uses: 20460
"<\000\000\000\000\000\000\000" # Uses: 20378
")0" # Uses: 20246
"\003\000\000\240" # Uses: 19089
"\000\002" # Uses: 18750
"U\0040" # Uses: 17181
".FeEEEo" # Uses: 16211
"U\000\021" # Uses: 15795
"\000\000\000\000\000\000\000\252" # Uses: 15889
"\376\377\377\377" # Uses: 14743
"\366\000" # Uses: 13570
"\000\200" # Uses: 13504
"\336\255$0\377\3770\006\023a" # Uses: 13255
"\377\377\377\377\377\377\377\026" # Uses: 12915
"\200\377\377\377\377\377\377\370" # Uses: 12418
"\001\000\000\000\000\000\000\021" # Uses: 11989
"u=" # Uses: 11016
"UU$" # Uses: 8967
"mountain view" # Uses: 7734
"U\004\004" # Uses: 7138
"U1\010" # Uses: 6238
"\033\000\000\000\000\000\000\000" # Uses: 4443
"\000\000\375\320" # Uses: 3642
"U\005U" # Uses: 2943
"zs" # Uses: 1667
###### End of recommended dictionary. ######
Done 38463466 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.MNx56BnK01 corpus/name_constraints`
```

