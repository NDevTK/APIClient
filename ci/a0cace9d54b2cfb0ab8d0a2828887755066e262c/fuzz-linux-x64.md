# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: a0cace9d54b2cfb0ab8d0a2828887755066e262c
run: https://github.com/NDevTK/APIClient/actions/runs/50680185931 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 21
```
  Downloaded is_terminal_polyfill v1.70.2
  Downloaded anyhow v1.0.102
  Downloaded crossbeam-deque v0.8.6
  Downloaded indexmap v2.14.0
  Downloaded winnow v1.0.3
  Downloaded serde_core v1.0.228
  Downloaded unicode-ident v1.0.24
  Downloaded libc v0.2.186
  Downloaded clap v4.6.1
  Downloaded anstyle-query v1.1.5
  Downloaded toml_datetime v1.1.1+spec-1.1.0
  Downloaded once_cell v1.21.4
  Downloaded rustc_version v0.4.1
  Downloaded rayon v1.12.0
  Downloaded serde v1.0.228
  Downloaded toml_writer v1.1.1+spec-1.1.0
  Downloaded serde_spanned v1.1.1
  Downloaded serde_json v1.0.150
  Downloaded crossbeam-utils v0.8.21
  Downloaded current_platform v0.2.0
  Downloaded linux-raw-sys v0.12.1
   Compiling serde_core v1.0.228
   Compiling proc-macro2 v1.0.106
   Compiling quote v1.0.45
   Compiling unicode-ident v1.0.24
   Compiling crossbeam-utils v0.8.21
   Compiling libc v0.2.186
   Compiling zmij v1.0.21
   Compiling utf8parse v0.2.2
   Compiling anstyle-parse v1.0.0
   Compiling crossbeam-epoch v0.9.18
   Compiling syn v2.0.117
   Compiling is_terminal_polyfill v1.70.2
   Compiling serde v1.0.228
   Compiling colorchoice v1.0.5
   Compiling anstyle-query v1.1.5
   Compiling thiserror v2.0.18
   Compiling anstyle v1.0.14
   Compiling serde_json v1.0.150
   Compiling camino v1.2.2
   Compiling getrandom v0.4.2
   Compiling rayon-core v1.13.0
   Compiling rustix v1.1.4
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling itoa v1.0.18
   Compiling cfg-if v1.0.4
   Compiling bitflags v2.11.1
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.0
   Compiling linux-raw-sys v0.12.1
   Compiling winnow v1.0.3
   Compiling anyhow v1.0.102
   Compiling current_platform v0.2.0
   Compiling strsim v0.11.1
   Compiling memchr v2.8.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling clap_builder v4.6.0
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling fastrand v2.4.1
   Compiling tempfile v3.27.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 20.30s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.TqKJ6FO5Ly corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 214
```
"\020\377\377\377\377\377\377\377" # Uses: 150
"\000\000\000\000\000\000\000\003" # Uses: 187
"\377\377\377\004" # Uses: 148
"\032\000\000\000" # Uses: 177
"\001\000\000\000\000\000\000@" # Uses: 164
"\002\000" # Uses: 148
"\207\001\000\000\000\000\000\000" # Uses: 153
"\377\377\377\377\377\377\377\027" # Uses: 164
"\251\000\000\000\000\000\000\000" # Uses: 142
"\000\212\\M" # Uses: 153
"\001\006" # Uses: 167
"\011\000\000\000" # Uses: 158
"\251\260y\000" # Uses: 160
"\001\000Af" # Uses: 148
"\377\377\377\377\377\377\377\004" # Uses: 154
"\000\204\000\000\000\000\000\000" # Uses: 135
"\001\332" # Uses: 125
"\005\000\000\000\000\000\000\000" # Uses: 130
"\001\000\000\000\000\000\000\022" # Uses: 146
"\027\001\000\000\000\000\000\000" # Uses: 138
"\377\377\377\017" # Uses: 128
"\001@" # Uses: 133
"\001\000\000\011" # Uses: 123
"\000\010" # Uses: 146
"\025\001\000\000\000\000\000\000" # Uses: 128
"\001\000\000\000\000\000\000\010" # Uses: 109
"\001\000\000\003" # Uses: 115
"\022\000" # Uses: 112
"\011\000\000\000\000\000\000\000" # Uses: 129
"\001\000\000\363" # Uses: 113
"\001\011" # Uses: 118
"\001\000\000\367" # Uses: 102
"\001\000\000\000\000\000\001\270" # Uses: 99
"\024\000\000\000\000\000\000\000" # Uses: 119
"\377\016" # Uses: 98
"\215\000\000\000" # Uses: 94
"\377\377\377\377\377\377\377\000" # Uses: 115
"\014\014\000\000\000\000\000\000" # Uses: 82
"\012\000\000\000" # Uses: 107
"\377\377\377\377\377\377~\331" # Uses: 96
"\003\320" # Uses: 84
"\000\000\000\000\000\000\000\016" # Uses: 93
"\000\000\000\000" # Uses: 94
"\363\000\000\000" # Uses: 93
"\001\000\000\000\000\000\013\320" # Uses: 101
"\000\000\000\010" # Uses: 91
"\377\377\377\377\377\377\377\001" # Uses: 77
"\001\000\002\320" # Uses: 75
"\377\353" # Uses: 83
"\377\014" # Uses: 89
"\000\004" # Uses: 78
"\005\000\000\000" # Uses: 76
"\377\022" # Uses: 76
"\377\377\377\016" # Uses: 70
"\320\002" # Uses: 66
"\014\000\000\000" # Uses: 79
"\377\377\377\000" # Uses: 61
"\210T" # Uses: 74
"00\000\000\000\000\000\000" # Uses: 59
"\003\273" # Uses: 66
"\267\350\377\000\000\000\000\000" # Uses: 63
"\001\000\000\000\000\000=\\" # Uses: 67
"\000\000\000\000\000\00000" # Uses: 57
"\323w\212\000" # Uses: 50
"\377\377\377\377" # Uses: 44
"\255\000\000\000" # Uses: 41
"\021\000" # Uses: 37
"\352\003\000\000" # Uses: 31
"\022\000\000\000" # Uses: 29
"\377\377\377\377\377\377\377\016" # Uses: 28
"\377\377\377\377\377\377\377?" # Uses: 25
"\000\000\000\000\000\000\002x" # Uses: 23
"\000\000\000\007" # Uses: 23
"\020\000" # Uses: 29
"\000\000\000\000\000\000\000\004" # Uses: 24
"\256\021\004\000\000\000\000\000" # Uses: 20
"\203\233\001\000\000\000\000\000" # Uses: 20
"B\007" # Uses: 20
###### End of recommended dictionary. ######
Done 316458 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.TqKJ6FO5Ly corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.KneCtn9Bgo corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\014" # Uses: 1478
"\363\377\377\377" # Uses: 1525
"\021\000\000\000\000\000\000\000" # Uses: 1437
"\001\000\000\000\000\000\000\004" # Uses: 1445
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \362>e\374\014\016\210\024\240\333[\363xE&\240J\205U\227\022AF\034\222KI\256\266\315+\236" # Uses: 1480
"(\000" # Uses: 1449
"\001\005" # Uses: 1386
"\004\000\000\000\000\000\000\000" # Uses: 1437
"\377\377\377\377\377\377\000\023" # Uses: 1471
"\001\000\000\000\000\000\000\027" # Uses: 1416
"\001\034" # Uses: 1414
"\013\000\000\000" # Uses: 1405
"\377\377\377\377\377\377\002\270" # Uses: 1436
"\373\377\377\377" # Uses: 1382
"\201\000" # Uses: 1431
"\333\210\327\0135+\2360Y\322\032Q\035\254}\343\300A\2054" # Uses: 1338
"\211\002\000\000" # Uses: 1392
"\001\000\000\000\000\000\000&" # Uses: 1351
"@\000\000\014" # Uses: 1323
"\016\000" # Uses: 1370
"\023\001\000\000\000\000\000\000" # Uses: 1315
"Y\004\000\000\000\000\000\000" # Uses: 1342
"\000\000\000\000\000\000\003\244" # Uses: 1342
"\000\000\000\000\000\000\000p" # Uses: 1328
"0\015\006\011*\206H\206\367\015\001\001\012\005\000" # Uses: 1347
"U\035\023" # Uses: 1285
"\000\000\000\000\000\000\000\004" # Uses: 1301
"\376\377\377\372" # Uses: 1204
"\001\000" # Uses: 1216
"\000\000\000\000\000\001\037\211" # Uses: 1226
"\377\377\377\374" # Uses: 1327
"\227\003\000\000\000\000\000\000" # Uses: 1232
"\001\000\000\001" # Uses: 1187
"\376\377\377\373" # Uses: 1133
"\012\000\000\000" # Uses: 1205
"\377\377\377\020" # Uses: 1163
"\324\003\000\000\000\000\000\000" # Uses: 1103
"\003\000\000\240" # Uses: 1090
"\010\000\000\000" # Uses: 1034
"\350\000\000\000" # Uses: 1011
"\000\000\000\000\000\000\000\035" # Uses: 1061
"\377\377\377\372" # Uses: 1089
"\016\000\000\000" # Uses: 976
"1\0170\015\006\003U\004\003\014\006targ" # Uses: 1016
"\001\000\000\003" # Uses: 972
"\377\023" # Uses: 1018
"\001\000\000\025" # Uses: 899
"\376\377\377\377\377\377\377\377" # Uses: 892
"\011\000\000\000" # Uses: 936
"\377\011" # Uses: 859
"\001\027" # Uses: 846
"\001\000\000\000\000\000\000\036" # Uses: 814
"0\015\006\011*\206H\206d\015\001\001\013\005\000" # Uses: 813
"0\015\006\011*\206H\206\367\015\001\001\013\005\020" # Uses: 790
"\004\000" # Uses: 889
"\377\377\377\377\377\377\004\030" # Uses: 671
"U\032\017" # Uses: 714
"\001\024" # Uses: 679
"\000\027" # Uses: 652
"TUUUUUU\001" # Uses: 652
"\377\377\377\377\377\377\002\236" # Uses: 652
"\0110" # Uses: 577
"\015\000\000\000\000\000\000\000" # Uses: 557
"0\011\000\000" # Uses: 489
"\001\000\000\022" # Uses: 548
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \374Q\332\201a\314\317\275\351\000\020]\342\261\275\271)\030\216\\\356rS\313\341H\357\003w\255\363\340" # Uses: 469
"(\000\000\000" # Uses: 490
"X\035\017" # Uses: 446
"U\025#" # Uses: 414
"\026\000" # Uses: 349
"\376\377\377\370" # Uses: 362
"\026\000\000@" # Uses: 263
"w\003\000\000" # Uses: 175
"\177\000" # Uses: 132
"\006\000\000\000" # Uses: 134
"\177\000\000\003" # Uses: 114
"\015\000" # Uses: 56
"\376\377\377\375" # Uses: 57
###### End of recommended dictionary. ######
Done 3463364 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.KneCtn9Bgo corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.u3eUzzfrJ5 corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#38069159	REDUCE cov: 448 ft: 859 corp: 230/9978b lim: 4096 exec/s: 475864 rss: 43Mb L: 117/149 MS: 2 PersAutoDict-CrossOver- DE: "\000\000\000\003"-
#38299510	REDUCE cov: 448 ft: 859 corp: 230/9976b lim: 4096 exec/s: 472833 rss: 43Mb L: 115/149 MS: 1 EraseBytes-
#38347281	REDUCE cov: 448 ft: 859 corp: 230/9975b lim: 4096 exec/s: 473423 rss: 43Mb L: 95/149 MS: 1 EraseBytes-
#38724467	REDUCE cov: 448 ft: 859 corp: 230/9965b lim: 4096 exec/s: 472249 rss: 43Mb L: 105/149 MS: 1 EraseBytes-
#39017830	REDUCE cov: 448 ft: 859 corp: 230/9957b lim: 4096 exec/s: 470094 rss: 43Mb L: 97/149 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000_"-
#40178422	NEW    cov: 451 ft: 862 corp: 231/9967b lim: 4096 exec/s: 472687 rss: 43Mb L: 10/149 MS: 2 CopyPart-ChangeByte-
#41721908	REDUCE cov: 451 ft: 862 corp: 231/9966b lim: 4096 exec/s: 468785 rss: 43Mb L: 96/149 MS: 1 EraseBytes-
#42444472	REDUCE cov: 451 ft: 862 corp: 231/9963b lim: 4096 exec/s: 471605 rss: 43Mb L: 52/149 MS: 4 EraseBytes-ChangeBit-ChangeBit-CopyPart-
#44342040	NEW    cov: 451 ft: 880 corp: 232/10058b lim: 4096 exec/s: 466758 rss: 43Mb L: 95/149 MS: 3 ChangeByte-ShuffleBytes-ChangeBit-
#46317673	REDUCE cov: 451 ft: 880 corp: 232/10057b lim: 4096 exec/s: 467855 rss: 43Mb L: 9/149 MS: 3 ShuffleBytes-EraseBytes-ChangeBinInt-
#46437924	REDUCE cov: 451 ft: 880 corp: 232/10056b lim: 4096 exec/s: 464379 rss: 43Mb L: 8/149 MS: 1 EraseBytes-
#46521385	REDUCE cov: 451 ft: 880 corp: 232/10042b lim: 4096 exec/s: 465213 rss: 43Mb L: 41/149 MS: 1 EraseBytes-
#46704689	REDUCE cov: 451 ft: 880 corp: 232/10037b lim: 4096 exec/s: 467046 rss: 43Mb L: 144/144 MS: 4 ChangeBit-EraseBytes-InsertRepeatedBytes-ChangeBinInt-
#46777138	REDUCE cov: 451 ft: 880 corp: 232/10029b lim: 4096 exec/s: 467771 rss: 43Mb L: 31/144 MS: 4 ChangeBinInt-ChangeByte-CopyPart-EraseBytes-
#46945686	REDUCE cov: 451 ft: 880 corp: 232/10028b lim: 4096 exec/s: 464808 rss: 43Mb L: 143/143 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: "\000\001"-
#47048248	REDUCE cov: 451 ft: 880 corp: 232/10027b lim: 4096 exec/s: 465824 rss: 43Mb L: 30/143 MS: 2 ChangeASCIIInt-EraseBytes-
#48071120	REDUCE cov: 451 ft: 880 corp: 232/10026b lim: 4096 exec/s: 466709 rss: 43Mb L: 29/143 MS: 2 CrossOver-EraseBytes-
#49582582	REDUCE cov: 451 ft: 880 corp: 232/10025b lim: 4096 exec/s: 463388 rss: 43Mb L: 28/143 MS: 2 ChangeASCIIInt-EraseBytes-
#50279040	REDUCE cov: 451 ft: 880 corp: 232/10020b lim: 4096 exec/s: 461275 rss: 43Mb L: 50/143 MS: 3 EraseBytes-ChangeBit-ChangeASCIIInt-
#53215732	REDUCE cov: 451 ft: 880 corp: 232/10004b lim: 4096 exec/s: 462745 rss: 43Mb L: 79/143 MS: 2 EraseBytes-ChangeBit-
#54533139	REDUCE cov: 451 ft: 880 corp: 232/10001b lim: 4096 exec/s: 462145 rss: 43Mb L: 38/143 MS: 2 EraseBytes-ChangeByte-
#55017091	REDUCE cov: 451 ft: 880 corp: 232/9996b lim: 4096 exec/s: 462328 rss: 43Mb L: 47/143 MS: 2 ChangeBinInt-EraseBytes-
#55313978	REDUCE cov: 451 ft: 880 corp: 232/9995b lim: 4096 exec/s: 460949 rss: 43Mb L: 37/143 MS: 2 ChangeBit-EraseBytes-
#55469848	DONE   cov: 451 ft: 880 corp: 232/9995b lim: 4096 exec/s: 458428 rss: 43Mb
###### Recommended dictionary. ######
"\005\000\000\000\000\000\000\000" # Uses: 89534
"\000\000\000\003" # Uses: 96008
"\377\377\377\377\377\377\3770" # Uses: 89775
"\037\000\000\020" # Uses: 95742
"\001\000\000\000" # Uses: 95905
"\000\000\000\000\000\000\000_" # Uses: 89822
"\037\000\000\017" # Uses: 96213
"!\000\000\016" # Uses: 96006
"*\004" # Uses: 96396
"\001\000\000\000\000\000\000_" # Uses: 89216
"*\006" # Uses: 96498
"9\000\000\000\000\000\000\000" # Uses: 89979
"\377\377" # Uses: 96344
"*\003" # Uses: 96682
"\001\000\000\000\000\000\000\000" # Uses: 90000
"\377\377\377\377\377\377\377\377" # Uses: 89827
"\001\000\000\000\000\000\000\002" # Uses: 89970
"\000\000\000\000\000\000\000-" # Uses: 89929
"*D" # Uses: 96357
"\000\014" # Uses: 96006
"\013\000\000\000" # Uses: 95782
"\200\000\000\001" # Uses: 96047
"\000\000\000\000" # Uses: 96237
"\"\003" # Uses: 95909
"\201\000\000\000" # Uses: 95668
"\000\000\000\000\000\000\000\005" # Uses: 89609
"\300\000\000m" # Uses: 95738
"\376\377\377\377\377\377\377\377" # Uses: 89884
"*C" # Uses: 95784
"\000\000\000\000\000\000\000\000" # Uses: 89855
"\001\000\000\000\000\000\000\014" # Uses: 89748
"\377\377\377\377\377\377\377\012" # Uses: 89862
"\001*" # Uses: 96296
"*f" # Uses: 95970
"\037\000\000\025" # Uses: 95374
"\014\000\000\000\000\000\000\000" # Uses: 89956
"\0033333333" # Uses: 89599
"\011\000" # Uses: 95484
"\004\004" # Uses: 95534
"\001\000\000\000\000\000 \024" # Uses: 88982
"~\003" # Uses: 93488
"8\000\000\000\000\000\000\000" # Uses: 87416
"\203\000\000\000\000\000\000\000" # Uses: 87628
"*\374" # Uses: 93763
"\013\000\000\300" # Uses: 92893
"\005\000\000\000" # Uses: 92295
"0\002" # Uses: 81906
" \000\000\020" # Uses: 80809
"!\000\000\020" # Uses: 75512
"\000\001" # Uses: 71139
"\005\000\000\200" # Uses: 53781
"UA" # Uses: 49559
"0\010" # Uses: 47366
###### End of recommended dictionary. ######
Done 55469848 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.u3eUzzfrJ5 corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.sTNauW1Ps3 corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\030" # Uses: 4431
"\377\377\377\001" # Uses: 4454
"\377\377\377\377\377\377\377K" # Uses: 4556
"0\000" # Uses: 4550
"\377\377\377\377\377\377\377#" # Uses: 4588
"1\0350\033\006\003U\004\003\014\024t`st intermediate ca" # Uses: 4467
"\034\000" # Uses: 4442
"\377\377\377\002" # Uses: 4377
"1\0350\033\006\003U\004\003\014\024tes[ intermediate ca" # Uses: 4467
"(\000\000\000" # Uses: 4520
"\032\000\000\200" # Uses: 4488
"1\0350\033\006\003U\004\003\014\024test intermediate \267a" # Uses: 4504
"\377\377\000E" # Uses: 4587
"\004\000\000\000" # Uses: 4467
"\212\"\000\000\000\000\000\000" # Uses: 4434
"+\275\003\000\000\000\000\000" # Uses: 4305
"\000\000\000\000\000\000\000\017" # Uses: 4523
"\201\000\000\000" # Uses: 4533
"\000\000\000\000\000\000\005\031" # Uses: 4345
"\377\200" # Uses: 4409
"\035\000\000\000\000\000\000\000" # Uses: 4261
"\377\377\377\205" # Uses: 4354
"U\035\017" # Uses: 4436
"U\035\021" # Uses: 4317
"\201\000\000\001" # Uses: 4267
"\377\377\377\377\377\377\000\360" # Uses: 4232
"http://example.com.foo.crl" # Uses: 4372
"\377\013" # Uses: 4242
"5\000\000\000\000\000\000\000" # Uses: 4254
"\000\000\000\000\000\000\000\035" # Uses: 4328
"\000\000\000\000\000\000\000\346" # Uses: 4138
"\015\000" # Uses: 4252
"\000\234" # Uses: 4232
"P\000\000\000\000\000\000\000" # Uses: 4150
"E\001\000\000" # Uses: 4334
"U\035\037" # Uses: 4258
"\177\000\000\022" # Uses: 4148
"\001\000\000\000\000\023\2452" # Uses: 4128
"\005\000\000\000\000\000\000\000" # Uses: 4185
"i\000\000\000\000\000\000\000" # Uses: 4092
"\033\000\000\000\000\000\000\000" # Uses: 4129
"U\035%" # Uses: 4021
"U\035\027" # Uses: 3947
"\026\001\000\000\000\000\000\000" # Uses: 3970
"\025\004\000\000\000\000\000\000" # Uses: 3997
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \210\"\307\353\244\0158\023t]88\236\254\364G'l\353\214\2211\370{N\237\356\245V\364\225\021" # Uses: 4009
"\377\377\377\020" # Uses: 4046
"\001\000\000\000\000\000\001\360" # Uses: 3996
"\003\010" # Uses: 3909
"\000\011" # Uses: 3926
"\001\000\000\000\000\000\000\010" # Uses: 3682
"\000\000\000\000\000\000\000@" # Uses: 3776
"\000\000\000\000\000\000\000\251" # Uses: 3643
"1\0350\033\006\003U\004\003\014\024test intermmdiate ca" # Uses: 3691
"\000\000\000\000\000\000\000\002" # Uses: 3701
"1\0350\033\006\003U\004\003\014\024tese\001\000\000termediate ca" # Uses: 3530
"\000\015" # Uses: 3520
"\001\373" # Uses: 3557
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \363\236\357\277\307\376/\023\276\304\261\001X#\036\351sl\317\316\363\2731i  \310\335\022\267{\203" # Uses: 3490
"\200\000\000\006" # Uses: 3431
"\000\000\001E" # Uses: 3254
"\012\000\000\000" # Uses: 3109
"\377\177" # Uses: 3196
"\000\020" # Uses: 3075
"\377\010" # Uses: 3165
"\014\000\000\000" # Uses: 2963
"1\0350\033\006\003U\004\003\014\024test \275ntermediate ca" # Uses: 2907
"\030\000\000\000" # Uses: 2758
"http://example.com/foo.crl" # Uses: 2755
"(\000" # Uses: 2740
"\373\000\000\000" # Uses: 2147
"\377\377\377\377\377\377\377\003" # Uses: 2077
"\375\377\377\377" # Uses: 1946
"1\0350\033\006\003U\004\003\014\024test i\222\213\232\215\222\232\233\217ate ca" # Uses: 1678
"\001\000\000\014" # Uses: 912
"\020\000\000\000\000\000\000\000" # Uses: 831
"1\0350\033\006\003U\004\003\014\024tes, intermediate ca" # Uses: 847
"\377\001" # Uses: 538
###### End of recommended dictionary. ######
Done 6727584 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.sTNauW1Ps3 corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.5Efu28dGRd corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\001" # Uses: 6643
"BloKIs" # Uses: 6669
"\377\377\377\364" # Uses: 6379
"Conte9999999999" # Uses: 6512
",\231\216v\021`\303\260m\202\372\251\375\307T]\233\332\236\266\003\020\371\222\252Q\012b\200\267BE" # Uses: 6372
"\000\000\000\014" # Uses: 6379
"\005\000\000\000" # Uses: 6280
"SejuenceSe" # Uses: 6154
"\001\000\000\000\000\000\000P" # Uses: 6328
"\000\000\000\200\000\000\000\000" # Uses: 6240
"\000\003" # Uses: 6099
"\360\377\377\377" # Uses: 6190
"\002\000\000\000" # Uses: 6243
"\000\000\000\005" # Uses: 5998
"Limited" # Uses: 6037
"\315\356\2373\005W*g~\032l\202\334\036\002\243[\021\312\346\246\2043\214\2377\376\032\310\332\354#" # Uses: 5959
"Ve" # Uses: 6051
"\377\377\377\377\377\377\377\000" # Uses: 5934
"\377\377\377\377\377\377\377\012" # Uses: 5900
"x\000\000\000\000\000\000\000" # Uses: 5736
"NumParenSPKIs" # Uses: 5714
"\377\377\377\375" # Uses: 5679
"\376\377\377\177\000\000\000\000" # Uses: 5566
"\006\000\000\000" # Uses: 5830
"NumPare" # Uses: 5420
"\001\000*L\210\017n\316" # Uses: 5139
"\263\030.(\232\343M\337+\346C\253y\302D0\026\005\372\017\036\252\346\321\017\271)`\012\370M\360" # Uses: 5138
"Sequenc" # Uses: 4883
"\377\377\377\370" # Uses: 5085
"\376\377\377\370" # Uses: 4952
"\352\022p]\347\304\217o\314\342\313\215\274T.\017\303\212\303\216\010\210\015\320J\002\357g\311:\3415" # Uses: 4984
" \000\000\000\000\000\000\000" # Uses: 4701
"\027\001\000\000\000\000\000\000" # Uses: 4607
"\002\000" # Uses: 4629
"\000\023" # Uses: 4571
"\007\000\000\000" # Uses: 4318
"\377\377\377\3770\310\035&" # Uses: 4326
"BlnceL" # Uses: 4258
"\005\000" # Uses: 4236
"\377\377)L\210\021\006," # Uses: 4145
"1\000\000\000\000\000\000\000" # Uses: 4239
"\376\377\377\372" # Uses: 4078
"\377\013" # Uses: 3945
"\000\000\000\013" # Uses: 3698
"\377\377\377\377\377\377\377\230" # Uses: 3666
"\377\377\377\377\377\377\0009" # Uses: 3395
"DeliraWpZ" # Uses: 3283
"\023\000" # Uses: 3255
"\031\000" # Uses: 3126
"\000\031" # Uses: 3113
"YD\020\210L*\000\000" # Uses: 3057
"'\000\000\000\000\000\000\000" # Uses: 2846
"\371\377\377\377" # Uses: 2917
"NumParenHguCRuM" # Uses: 2758
"-umPes" # Uses: 2629
"J\000\000\000" # Uses: 2387
"\030\000\000\000\000\000\000\000" # Uses: 2305
")\354Cm\257\372c\322_P,\311\225\"wX\030v\366\211?\353x:\004D\246\365\347:\244\"" # Uses: 2124
"BlockedSPKI" # Uses: 2013
"DmltaFrom" # Uses: 2071
"Co~tentTypa" # Uses: 2002
"mPreNqun" # Uses: 1856
"\000\000\000\000\000\000\004B" # Uses: 1740
"\030\000\000\000" # Uses: 1827
"\001\000\000\000\000\000\000\003" # Uses: 1732
"U\000\000\000" # Uses: 1635
"NotAtefrts" # Uses: 1204
"\026\000\000\000" # Uses: 903
"\027\000" # Uses: 772
"\000*" # Uses: 768
"\001\0000(" # Uses: 717
"\001\000\000\000\000\000\000\004" # Uses: 740
"\377\012" # Uses: 703
"Blocknce" # Uses: 586
"\377\021" # Uses: 650
"\377\377\377\377\377\377\377\020" # Uses: 364
"\377\377\377\377\377\377\377%" # Uses: 238
"\000\000\000\000\000\000\000\011" # Uses: 234
###### End of recommended dictionary. ######
Done 16387547 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.5Efu28dGRd corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.ihoZe7Mucc corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\007\000\000\000" # Uses: 2205
"\000\000\000\000\000\000\000\"" # Uses: 2256
"\014\000\000\000" # Uses: 2338
"1\203" # Uses: 2252
"\001\000\000\000\000\000\000D" # Uses: 2218
"\013\012\000\000" # Uses: 2200
"\376\377\377\377" # Uses: 2054
"\375\320" # Uses: 2184
"\003\003" # Uses: 2150
"\377\377\377\377\377\377\377\000" # Uses: 2147
"Z0\000\000" # Uses: 2225
"\377\377\377\377\377\377\377\336" # Uses: 2176
"M\000\000\000\000\000\000\000" # Uses: 2112
"(\000\000\000\000\000\000\000" # Uses: 2090
"\001\000\000\000\000\003\272\024" # Uses: 2071
")\000\000\000\000\000\000\000" # Uses: 2014
"+)))" # Uses: 2041
"\001\000\000\000\000\000\000\010" # Uses: 2005
"\001\000\000\000\000\000\000\000" # Uses: 2005
"\001\012" # Uses: 1918
"\004\001" # Uses: 1986
"\277\000?\204" # Uses: 1874
"\001\000\000\000\000\000\000\005" # Uses: 1864
"\000\001\000\000\000\000\000\000" # Uses: 1780
"\000\000\375\360" # Uses: 1834
"\001\014" # Uses: 1775
"\335\034\010\000\000\000\000\000" # Uses: 1691
"\001\000\000\000\000\000\000\001" # Uses: 1741
"\000\033" # Uses: 1827
"#\000\000\000\000\000\000\000" # Uses: 1687
"\001\000\000\000\000\000\000\007" # Uses: 1758
"\377\377\377\377\377\377\377\023" # Uses: 1651
"\000\000\000\000\000\000\000+" # Uses: 1663
"\000\000\000\000\000\000\000\017" # Uses: 1607
"(\000" # Uses: 1629
"\377\376" # Uses: 1611
":\000\000\000\000\000\000\000" # Uses: 1605
"\227\003\000\000\000\000\000\000" # Uses: 1446
"\375\377" # Uses: 1565
"\006\000" # Uses: 1598
"\000\0000Z" # Uses: 1525
"\377 " # Uses: 1476
"\261\000\000\000\000\000\000\000" # Uses: 1477
"\001\001" # Uses: 1329
"\360\375\000\000" # Uses: 1332
"\377\377\377\177" # Uses: 1294
"\000\000\000\000\000\000\000\001" # Uses: 1150
"\026\000\000\000\000\000\000\000" # Uses: 1209
"w\000\000\000\000\000\000\000" # Uses: 1229
"\026\000\000\000" # Uses: 1155
"\377\377\377\377\377\377\001/" # Uses: 1162
" \000\000\000\000\000\000\000" # Uses: 1139
"\000\000\000\000\000\000\000\003" # Uses: 1044
"0@" # Uses: 1103
"\001\00099" # Uses: 1049
"\377\177" # Uses: 1025
"4\000\000\000\000\000\000\000" # Uses: 974
"54" # Uses: 994
".\000\000\000\000\000\000\000" # Uses: 990
"\015\000\000\000\000\000\000\000" # Uses: 918
"\006\000\000\000\000\000\000\000" # Uses: 877
"\001\000\000\000\000\000\000\011" # Uses: 867
"\376\377\377\377\377\377\377\377" # Uses: 826
"\377\377\000\000" # Uses: 784
"51\000\000" # Uses: 570
"\377\377\377\377\377\377\377\003" # Uses: 608
"\376\004" # Uses: 514
"\376\376" # Uses: 540
"61\000\000" # Uses: 515
"\000\020" # Uses: 475
"\320\375" # Uses: 441
"\200\000\000\000" # Uses: 460
"\031\000\000@" # Uses: 370
"\377\377\374\360" # Uses: 317
"\000\000\000 " # Uses: 257
"\377\377\377\377\377\377\377*" # Uses: 274
"\003\000\000\000\000\000\000\000" # Uses: 64
"\001\000\000\000\000\000\000\024" # Uses: 48
###### End of recommended dictionary. ######
Done 3847033 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.ihoZe7Mucc corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.hE91b2p2Y1 corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 117
```
#2230853	REDUCE cov: 2086 ft: 13390 corp: 3086/454Kb lim: 684 exec/s: 19398 rss: 43Mb L: 383/684 MS: 3 InsertByte-InsertRepeatedBytes-EraseBytes-
#2231559	REDUCE cov: 2086 ft: 13390 corp: 3086/454Kb lim: 684 exec/s: 19404 rss: 43Mb L: 265/684 MS: 1 EraseBytes-
#2231953	NEW    cov: 2086 ft: 13393 corp: 3087/455Kb lim: 684 exec/s: 19408 rss: 43Mb L: 679/684 MS: 4 ShuffleBytes-InsertByte-ChangeBinInt-CopyPart-
#2232114	REDUCE cov: 2086 ft: 13393 corp: 3087/455Kb lim: 684 exec/s: 19409 rss: 43Mb L: 25/684 MS: 1 EraseBytes-
#2232280	REDUCE cov: 2086 ft: 13393 corp: 3087/455Kb lim: 684 exec/s: 19411 rss: 43Mb L: 203/684 MS: 1 EraseBytes-
#2232427	REDUCE cov: 2086 ft: 13393 corp: 3087/455Kb lim: 684 exec/s: 19412 rss: 43Mb L: 132/684 MS: 2 InsertByte-EraseBytes-
#2232453	REDUCE cov: 2086 ft: 13393 corp: 3087/455Kb lim: 684 exec/s: 19412 rss: 43Mb L: 465/684 MS: 1 EraseBytes-
#2232559	REDUCE cov: 2086 ft: 13393 corp: 3087/455Kb lim: 684 exec/s: 19413 rss: 43Mb L: 56/684 MS: 1 EraseBytes-
#2232775	REDUCE cov: 2086 ft: 13393 corp: 3087/455Kb lim: 684 exec/s: 19415 rss: 43Mb L: 10/684 MS: 1 EraseBytes-
#2233136	REDUCE cov: 2086 ft: 13394 corp: 3088/455Kb lim: 684 exec/s: 19418 rss: 43Mb L: 285/684 MS: 1 EraseBytes-
#2233532	NEW    cov: 2086 ft: 13395 corp: 3089/456Kb lim: 684 exec/s: 19422 rss: 43Mb L: 611/684 MS: 1 ChangeBinInt-
#2233639	REDUCE cov: 2086 ft: 13395 corp: 3089/456Kb lim: 684 exec/s: 19422 rss: 43Mb L: 146/684 MS: 2 ChangeASCIIInt-EraseBytes-
#2233920	REDUCE cov: 2086 ft: 13395 corp: 3089/455Kb lim: 684 exec/s: 19425 rss: 43Mb L: 406/684 MS: 1 EraseBytes-
#2233975	REDUCE cov: 2086 ft: 13395 corp: 3089/455Kb lim: 684 exec/s: 19425 rss: 43Mb L: 70/684 MS: 5 CrossOver-ChangeByte-ChangeBinInt-ChangeBit-EraseBytes-
#2234027	REDUCE cov: 2086 ft: 13395 corp: 3089/455Kb lim: 684 exec/s: 19426 rss: 43Mb L: 43/684 MS: 2 InsertByte-EraseBytes-
#2234733	REDUCE cov: 2086 ft: 13395 corp: 3089/455Kb lim: 684 exec/s: 19432 rss: 43Mb L: 23/684 MS: 1 EraseBytes-
#2234912	REDUCE cov: 2086 ft: 13397 corp: 3090/456Kb lim: 684 exec/s: 19434 rss: 43Mb L: 325/684 MS: 4 ChangeBit-PersAutoDict-ChangeByte-ChangeBinInt- DE: "\377\000"-
#2235453	REDUCE cov: 2086 ft: 13397 corp: 3090/456Kb lim: 684 exec/s: 19438 rss: 43Mb L: 18/684 MS: 1 EraseBytes-
#2235491	REDUCE cov: 2086 ft: 13397 corp: 3090/456Kb lim: 684 exec/s: 19439 rss: 43Mb L: 47/684 MS: 3 EraseBytes-ShuffleBytes-CopyPart-
#2235492	REDUCE cov: 2086 ft: 13397 corp: 3090/456Kb lim: 684 exec/s: 19439 rss: 43Mb L: 7/684 MS: 1 EraseBytes-
#2235672	REDUCE cov: 2086 ft: 13397 corp: 3090/456Kb lim: 684 exec/s: 19440 rss: 43Mb L: 393/684 MS: 5 ChangeASCIIInt-ShuffleBytes-ChangeASCIIInt-ChangeByte-EraseBytes-
#2235728	NEW    cov: 2087 ft: 13405 corp: 3091/456Kb lim: 684 exec/s: 19441 rss: 43Mb L: 682/684 MS: 1 CopyPart-
#2236035	REDUCE cov: 2087 ft: 13405 corp: 3091/456Kb lim: 684 exec/s: 19443 rss: 43Mb L: 75/684 MS: 2 ChangeByte-EraseBytes-
#2236076	NEW    cov: 2087 ft: 13406 corp: 3092/457Kb lim: 684 exec/s: 19444 rss: 43Mb L: 674/684 MS: 1 CopyPart-
#2236082	REDUCE cov: 2087 ft: 13406 corp: 3092/457Kb lim: 684 exec/s: 19444 rss: 43Mb L: 24/684 MS: 1 EraseBytes-
#2236239	REDUCE cov: 2087 ft: 13406 corp: 3092/457Kb lim: 684 exec/s: 19445 rss: 43Mb L: 94/684 MS: 2 ChangeBit-EraseBytes-
#2236378	NEW    cov: 2087 ft: 13408 corp: 3093/458Kb lim: 684 exec/s: 19446 rss: 43Mb L: 647/684 MS: 4 ChangeByte-ChangeBit-ChangeBit-CopyPart-
#2236409	NEW    cov: 2087 ft: 13412 corp: 3094/458Kb lim: 684 exec/s: 19447 rss: 43Mb L: 622/684 MS: 1 ChangeBinInt-
#2236463	REDUCE cov: 2087 ft: 13412 corp: 3094/458Kb lim: 684 exec/s: 19447 rss: 43Mb L: 65/684 MS: 4 ShuffleBytes-ShuffleBytes-InsertByte-EraseBytes-
#2236529	REDUCE cov: 2087 ft: 13412 corp: 3094/458Kb lim: 684 exec/s: 19448 rss: 43Mb L: 36/684 MS: 1 EraseBytes-
#2236980	NEW    cov: 2087 ft: 13420 corp: 3095/459Kb lim: 684 exec/s: 19452 rss: 43Mb L: 652/684 MS: 1 CopyPart-
#2236996	NEW    cov: 2087 ft: 13423 corp: 3096/460Kb lim: 684 exec/s: 19452 rss: 43Mb L: 679/684 MS: 1 ChangeBit-
#2237012	REDUCE cov: 2087 ft: 13423 corp: 3096/459Kb lim: 684 exec/s: 19452 rss: 43Mb L: 154/684 MS: 1 EraseBytes-
#2237058	REDUCE cov: 2087 ft: 13423 corp: 3096/459Kb lim: 684 exec/s: 19284 rss: 43Mb L: 12/684 MS: 1 EraseBytes-
#2237274	REDUCE cov: 2087 ft: 13423 corp: 3096/459Kb lim: 684 exec/s: 19286 rss: 43Mb L: 348/684 MS: 1 EraseBytes-
#2237356	NEW    cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19287 rss: 43Mb L: 403/684 MS: 2 ChangeASCIIInt-InsertByte-
#2237450	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19288 rss: 43Mb L: 321/684 MS: 4 ChangeBit-PersAutoDict-ShuffleBytes-EraseBytes- DE: "4 \377\377"-
#2237496	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19288 rss: 43Mb L: 22/684 MS: 1 EraseBytes-
#2237692	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19290 rss: 43Mb L: 27/684 MS: 1 EraseBytes-
#2237853	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19291 rss: 43Mb L: 170/684 MS: 1 EraseBytes-
#2238464	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19297 rss: 43Mb L: 60/684 MS: 1 EraseBytes-
#2238661	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19298 rss: 43Mb L: 14/684 MS: 2 CMP-EraseBytes- DE: "pe"-
#2238917	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19301 rss: 43Mb L: 5/684 MS: 1 EraseBytes-
#2239083	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19302 rss: 43Mb L: 31/684 MS: 1 EraseBytes-
#2239119	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19302 rss: 43Mb L: 34/684 MS: 1 EraseBytes-
#2239612	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19307 rss: 43Mb L: 33/684 MS: 3 CopyPart-EraseBytes-EraseBytes-
#2239913	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19309 rss: 43Mb L: 88/684 MS: 1 EraseBytes-
#2240204	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19312 rss: 43Mb L: 599/684 MS: 1 EraseBytes-

thread '<unnamed>' (5365) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5365== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 1 CopyPart-; base unit: ce58fd862014a6b5de0bbaba0ae9daac43d4a8df
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-c657ccc279da3c66211e21fd6b8557be9206cabd

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-c657ccc279da3c66211e21fd6b8557be9206cabd

Output of `std::fmt::Debug`:

	[49, 50, 44, 46, 48, 46, 32, 37, 0, 195, 179, 123, 116, 0, 0, 55, 46, 102, 194, 179, 37, 195, 179, 116, 0, 0, 0, 49, 46, 57, 46, 48, 49, 50, 55, 46, 120, 110, 45, 45, 101, 120, 97, 109, 45, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 97, 109, 45, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 97, 109, 45, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 100, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 116, 65, 113, 97, 46, 116, 101, 115, 0, 111, 109, 49, 50, 55, 44, 51, 46, 52, 46, 217, 147, 46, 97, 51, 124, 0, 50, 50, 32, 102, 194, 109, 49]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-c657ccc279da3c66211e21fd6b8557be9206cabd

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-c657ccc279da3c66211e21fd6b8557be9206cabd

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.hE91b2p2Y1 corpus/dns_hosts_parse`
```
reasons:
```
17762-#2239913	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19309 rss: 43Mb L: 88/684 MS: 1 EraseBytes-
17763-#2240204	REDUCE cov: 2087 ft: 13424 corp: 3097/460Kb lim: 684 exec/s: 19312 rss: 43Mb L: 599/684 MS: 1 EraseBytes-
17764-
17765:thread '<unnamed>' (5365) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
17766-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
17767-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
17768-==5365== ERROR: libFuzzer: deadly signal
17769-NOTE: libFuzzer has rudimentary signal handlers.
17770-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
17771-SUMMARY: libFuzzer: deadly signal
17772-MS: 1 CopyPart-; base unit: ce58fd862014a6b5de0bbaba0ae9daac43d4a8df
17773-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-c657ccc279da3c66211e21fd6b8557be9206cabd
17774-
17775-────────────────────────────────────────────────────────────────────────────────
17776-
17777-Failing input:
17778-
17779-	artifacts/dns_hosts_parse/crash-c657ccc279da3c66211e21fd6b8557be9206cabd
17780-
17781-Output of `std::fmt::Debug`:
17782-
17783-	[49, 50, 44, 46, 48, 46, 32, 37, 0, 195, 179, 123, 116, 0, 0, 55, 46, 102, 194, 179, 37, 195, 179, 116, 0, 0, 0, 49, 46, 57, 46, 48, 49, 50, 55, 46, 120, 110, 45, 45, 101, 120, 97, 109, 45, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 97, 109, 45, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 97, 109, 45, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 100, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 116, 65, 113, 97, 46, 116, 101, 115, 0, 111, 109, 49, 50, 55, 44, 51, 46, 52, 46, 217, 147, 46, 97, 51, 124, 0, 50, 50, 32, 102, 194, 109, 49]
17784-
17785-Reproduce with:
17786-
17787-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-c657ccc279da3c66211e21fd6b8557be9206cabd
17788-
17789-Minimize test case with:
17790-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.AjlO4fzao2 corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 122
```
#477609	REDUCE cov: 44 ft: 64 corp: 24/505b lim: 4096 exec/s: 0 rss: 42Mb L: 16/111 MS: 3 CrossOver-InsertByte-EraseBytes-
#502026	REDUCE cov: 44 ft: 64 corp: 24/504b lim: 4096 exec/s: 0 rss: 42Mb L: 15/111 MS: 2 ChangeBit-EraseBytes-
#513932	REDUCE cov: 44 ft: 64 corp: 24/502b lim: 4096 exec/s: 0 rss: 42Mb L: 37/111 MS: 1 EraseBytes-
#517373	REDUCE cov: 44 ft: 64 corp: 24/500b lim: 4096 exec/s: 0 rss: 42Mb L: 109/109 MS: 1 EraseBytes-
#622189	REDUCE cov: 44 ft: 64 corp: 24/499b lim: 4096 exec/s: 0 rss: 42Mb L: 36/109 MS: 1 EraseBytes-
#624870	REDUCE cov: 44 ft: 64 corp: 24/498b lim: 4096 exec/s: 0 rss: 42Mb L: 35/109 MS: 1 EraseBytes-
#751997	REDUCE cov: 44 ft: 64 corp: 24/497b lim: 4096 exec/s: 0 rss: 42Mb L: 20/109 MS: 2 EraseBytes-ChangeBinInt-
#1195892	REDUCE cov: 44 ft: 64 corp: 24/496b lim: 4096 exec/s: 0 rss: 42Mb L: 60/109 MS: 5 ShuffleBytes-InsertByte-EraseBytes-ChangeBit-CopyPart-
#1352911	REDUCE cov: 44 ft: 64 corp: 24/495b lim: 4096 exec/s: 0 rss: 42Mb L: 59/109 MS: 4 ShuffleBytes-CopyPart-ChangeBit-EraseBytes-
#1813868	REDUCE cov: 44 ft: 64 corp: 24/494b lim: 4096 exec/s: 1813868 rss: 42Mb L: 108/108 MS: 3 CMP-EraseBytes-ChangeBinInt- DE: "\377\377\377\377"-
#1824071	REDUCE cov: 44 ft: 64 corp: 24/492b lim: 4096 exec/s: 1824071 rss: 42Mb L: 29/108 MS: 3 EraseBytes-EraseBytes-CrossOver-
#1933648	REDUCE cov: 44 ft: 64 corp: 24/491b lim: 4096 exec/s: 1933648 rss: 42Mb L: 107/107 MS: 2 CopyPart-EraseBytes-
#2024333	REDUCE cov: 44 ft: 64 corp: 24/490b lim: 4096 exec/s: 2024333 rss: 42Mb L: 22/107 MS: 5 ChangeBit-InsertByte-EraseBytes-InsertRepeatedBytes-EraseBytes-
#2033911	REDUCE cov: 44 ft: 64 corp: 24/489b lim: 4096 exec/s: 2033911 rss: 42Mb L: 21/107 MS: 3 ChangeByte-EraseBytes-InsertByte-
#2115413	REDUCE cov: 44 ft: 64 corp: 24/488b lim: 4096 exec/s: 2115413 rss: 42Mb L: 106/106 MS: 2 ChangeBinInt-EraseBytes-
#2170422	REDUCE cov: 44 ft: 64 corp: 24/487b lim: 4096 exec/s: 2170422 rss: 42Mb L: 58/106 MS: 4 ChangeBit-ChangeByte-ChangeBit-EraseBytes-
#2218124	REDUCE cov: 44 ft: 64 corp: 24/486b lim: 4096 exec/s: 2218124 rss: 42Mb L: 34/106 MS: 2 EraseBytes-CopyPart-
#2311251	REDUCE cov: 44 ft: 64 corp: 24/485b lim: 4096 exec/s: 2311251 rss: 42Mb L: 105/105 MS: 2 EraseBytes-CrossOver-
#2398764	REDUCE cov: 44 ft: 64 corp: 24/484b lim: 4096 exec/s: 2398764 rss: 42Mb L: 19/105 MS: 3 ChangeBinInt-EraseBytes-CopyPart-
#2514797	REDUCE cov: 44 ft: 64 corp: 24/483b lim: 4096 exec/s: 2514797 rss: 42Mb L: 57/105 MS: 3 CrossOver-InsertByte-EraseBytes-
#2556879	REDUCE cov: 44 ft: 64 corp: 24/482b lim: 4096 exec/s: 2556879 rss: 42Mb L: 104/104 MS: 2 EraseBytes-CopyPart-
#2616637	REDUCE cov: 44 ft: 64 corp: 24/481b lim: 4096 exec/s: 2616637 rss: 42Mb L: 33/104 MS: 3 EraseBytes-ChangeBit-CopyPart-
#2619755	REDUCE cov: 44 ft: 64 corp: 24/480b lim: 4096 exec/s: 2619755 rss: 42Mb L: 56/104 MS: 3 ChangeByte-EraseBytes-InsertByte-
#2809117	REDUCE cov: 44 ft: 64 corp: 24/479b lim: 4096 exec/s: 2809117 rss: 42Mb L: 55/104 MS: 2 EraseBytes-CopyPart-
#2941008	REDUCE cov: 44 ft: 64 corp: 24/478b lim: 4096 exec/s: 2941008 rss: 42Mb L: 54/104 MS: 1 EraseBytes-
#3291835	REDUCE cov: 44 ft: 64 corp: 24/477b lim: 4096 exec/s: 1645917 rss: 42Mb L: 33/104 MS: 2 EraseBytes-PersAutoDict- DE: "\377\377"-
#3436194	REDUCE cov: 44 ft: 64 corp: 24/476b lim: 4096 exec/s: 1718097 rss: 42Mb L: 32/104 MS: 4 CrossOver-CopyPart-ShuffleBytes-EraseBytes-
#3507076	REDUCE cov: 44 ft: 64 corp: 24/475b lim: 4096 exec/s: 1753538 rss: 42Mb L: 103/103 MS: 2 CopyPart-EraseBytes-
#3729308	REDUCE cov: 44 ft: 64 corp: 24/473b lim: 4096 exec/s: 1864654 rss: 42Mb L: 101/101 MS: 2 CrossOver-EraseBytes-
#3941356	REDUCE cov: 44 ft: 64 corp: 24/472b lim: 4096 exec/s: 1970678 rss: 42Mb L: 31/101 MS: 3 CrossOver-InsertByte-EraseBytes-
#4032278	REDUCE cov: 44 ft: 64 corp: 24/471b lim: 4096 exec/s: 2016139 rss: 42Mb L: 53/101 MS: 2 CrossOver-EraseBytes-
#4129627	REDUCE cov: 44 ft: 64 corp: 24/467b lim: 4096 exec/s: 2064813 rss: 42Mb L: 25/101 MS: 4 PersAutoDict-InsertByte-CrossOver-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#4194304	pulse  cov: 44 ft: 64 corp: 24/467b lim: 4096 exec/s: 2097152 rss: 42Mb
#4324736	REDUCE cov: 44 ft: 64 corp: 24/466b lim: 4096 exec/s: 2162368 rss: 42Mb L: 32/101 MS: 4 EraseBytes-ChangeBit-ChangeBit-PersAutoDict- DE: "\001\000"-
#4399945	REDUCE cov: 44 ft: 64 corp: 24/465b lim: 4096 exec/s: 2199972 rss: 42Mb L: 24/101 MS: 4 ShuffleBytes-ChangeByte-EraseBytes-CrossOver-
#4565118	REDUCE cov: 44 ft: 64 corp: 24/462b lim: 4096 exec/s: 1521706 rss: 42Mb L: 50/101 MS: 2 CopyPart-EraseBytes-
#4600098	REDUCE cov: 44 ft: 64 corp: 24/461b lim: 4096 exec/s: 1533366 rss: 42Mb L: 100/100 MS: 5 ShuffleBytes-CMP-InsertByte-ShuffleBytes-EraseBytes- DE: "\001\000\000\000"-
#4623866	REDUCE cov: 44 ft: 64 corp: 24/460b lim: 4096 exec/s: 1541288 rss: 42Mb L: 30/100 MS: 3 EraseBytes-ChangeBinInt-CrossOver-
#4850834	REDUCE cov: 44 ft: 64 corp: 24/458b lim: 4096 exec/s: 1616944 rss: 42Mb L: 98/98 MS: 3 CrossOver-ChangeBit-EraseBytes-
#4900596	REDUCE cov: 44 ft: 64 corp: 24/457b lim: 4096 exec/s: 1633532 rss: 42Mb L: 29/98 MS: 2 CopyPart-EraseBytes-
#4961925	REDUCE cov: 44 ft: 64 corp: 24/456b lim: 4096 exec/s: 1653975 rss: 42Mb L: 23/98 MS: 4 EraseBytes-ChangeBit-ChangeByte-PersAutoDict- DE: "\001\000"-
#5246386	REDUCE cov: 44 ft: 64 corp: 24/455b lim: 4096 exec/s: 1748795 rss: 42Mb L: 97/97 MS: 1 EraseBytes-
#5433496	REDUCE cov: 44 ft: 64 corp: 24/454b lim: 4096 exec/s: 1811165 rss: 42Mb L: 96/96 MS: 5 EraseBytes-ChangeByte-CopyPart-ChangeASCIIInt-CopyPart-
#6100493	REDUCE cov: 44 ft: 64 corp: 24/452b lim: 4096 exec/s: 1525123 rss: 42Mb L: 94/94 MS: 2 CopyPart-EraseBytes-
#6353854	REDUCE cov: 44 ft: 64 corp: 24/451b lim: 4096 exec/s: 1588463 rss: 42Mb L: 93/93 MS: 1 EraseBytes-
#6404706	REDUCE cov: 44 ft: 64 corp: 24/450b lim: 4096 exec/s: 1601176 rss: 42Mb L: 92/92 MS: 2 ChangeByte-EraseBytes-
#6523192	REDUCE cov: 44 ft: 64 corp: 24/449b lim: 4096 exec/s: 1630798 rss: 42Mb L: 91/91 MS: 1 EraseBytes-
#6971311	REDUCE cov: 44 ft: 64 corp: 24/448b lim: 4096 exec/s: 1742827 rss: 42Mb L: 90/90 MS: 4 ShuffleBytes-InsertRepeatedBytes-EraseBytes-EraseBytes-
#6973418	REDUCE cov: 44 ft: 64 corp: 24/443b lim: 4096 exec/s: 1743354 rss: 42Mb L: 85/85 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377"-
#6973901	REDUCE cov: 44 ft: 64 corp: 24/442b lim: 4096 exec/s: 1743475 rss: 42Mb L: 84/84 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#7083837	REDUCE cov: 44 ft: 64 corp: 24/440b lim: 4096 exec/s: 1770959 rss: 42Mb L: 82/82 MS: 1 EraseBytes-
#7309999	REDUCE cov: 44 ft: 64 corp: 24/439b lim: 4096 exec/s: 1827499 rss: 42Mb L: 81/81 MS: 2 EraseBytes-CopyPart-
#7377116	REDUCE cov: 44 ft: 64 corp: 24/438b lim: 4096 exec/s: 1844279 rss: 42Mb L: 28/81 MS: 2 CrossOver-EraseBytes-
#7385429	REDUCE cov: 44 ft: 64 corp: 24/437b lim: 4096 exec/s: 1846357 rss: 42Mb L: 80/80 MS: 3 EraseBytes-CrossOver-CopyPart-
#7385685	REDUCE cov: 44 ft: 64 corp: 24/436b lim: 4096 exec/s: 1846421 rss: 42Mb L: 79/79 MS: 1 EraseBytes-
#7390226	REDUCE cov: 44 ft: 64 corp: 24/435b lim: 4096 exec/s: 1847556 rss: 42Mb L: 78/78 MS: 1 EraseBytes-
#7496805	REDUCE cov: 44 ft: 64 corp: 24/433b lim: 4096 exec/s: 1874201 rss: 42Mb L: 30/78 MS: 4 ChangeByte-CrossOver-EraseBytes-CrossOver-
#7521357	REDUCE cov: 44 ft: 64 corp: 24/432b lim: 4096 exec/s: 1880339 rss: 42Mb L: 77/77 MS: 2 CopyPart-EraseBytes-
#7569087	REDUCE cov: 44 ft: 64 corp: 24/431b lim: 4096 exec/s: 1513817 rss: 42Mb L: 29/77 MS: 4 CopyPart-ChangeByte-ShuffleBytes-EraseBytes-
#7609744	REDUCE cov: 44 ft: 64 corp: 24/430b lim: 4096 exec/s: 1521948 rss: 42Mb L: 27/77 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#8234783	REDUCE cov: 44 ft: 64 corp: 24/429b lim: 4096 exec/s: 1646956 rss: 42Mb L: 49/77 MS: 4 CopyPart-ShuffleBytes-EraseBytes-EraseBytes-
#8388608	pulse  cov: 44 ft: 64 corp: 24/429b lim: 4096 exec/s: 1677721 rss: 42Mb
#8843441	REDUCE cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1768688 rss: 42Mb L: 47/77 MS: 3 ChangeBit-EraseBytes-CrossOver-
#9771820	REDUCE cov: 44 ft: 64 corp: 24/426b lim: 4096 exec/s: 1628636 rss: 42Mb L: 46/77 MS: 4 InsertByte-EraseBytes-ChangeBit-CopyPart-
#9942182	REDUCE cov: 44 ft: 64 corp: 24/425b lim: 4096 exec/s: 1657030 rss: 42Mb L: 45/77 MS: 2 EraseBytes-CopyPart-
#16777216	pulse  cov: 44 ft: 64 corp: 24/425b lim: 4096 exec/s: 1525201 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 24/425b lim: 4096 exec/s: 1525201 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/425b lim: 4096 exec/s: 1525201 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/425b lim: 4096 exec/s: 1508064 rss: 42Mb
#181190227	DONE   cov: 44 ft: 64 corp: 24/425b lim: 4096 exec/s: 1497439 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 2323953
"\000\000\000\000\000\000\001\000" # Uses: 2321929
"\001\000" # Uses: 2422200
"\000\000\000\000\000\000\000\010" # Uses: 2313897
"\377\377" # Uses: 2412592
"\377\377\377\377" # Uses: 2348230
"\001\000\000\000" # Uses: 2305208
###### End of recommended dictionary. ######
Done 181190227 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.AjlO4fzao2 corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.IHEoKRYKuz corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#24371468	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 248688 rss: 42Mb L: 241/2922 MS: 4 ChangeBit-CrossOver-ShuffleBytes-EraseBytes-
#24557339	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 248053 rss: 42Mb L: 233/2922 MS: 1 EraseBytes-
#24717261	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247172 rss: 42Mb L: 2825/2922 MS: 2 CopyPart-EraseBytes-
#24724768	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247247 rss: 42Mb L: 2852/2922 MS: 2 ChangeBinInt-EraseBytes-
#25376793	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 248792 rss: 42Mb L: 226/2922 MS: 5 ChangeBit-ChangeBinInt-CMP-CopyPart-EraseBytes- DE: "\377\377\377\377\377\377\377Q"-
#25460444	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247188 rss: 42Mb L: 218/2922 MS: 1 EraseBytes-
#25472491	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247305 rss: 42Mb L: 988/2922 MS: 2 ShuffleBytes-EraseBytes-
#25709227	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247204 rss: 42Mb L: 210/2922 MS: 1 EraseBytes-
#26384353	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 248908 rss: 42Mb L: 204/2922 MS: 1 EraseBytes-
#26950810	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247255 rss: 42Mb L: 982/2922 MS: 2 EraseBytes-InsertRepeatedBytes-
#27007375	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247774 rss: 42Mb L: 155/2922 MS: 5 ChangeBit-ShuffleBytes-InsertByte-CopyPart-EraseBytes-
#27741180	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247689 rss: 42Mb L: 249/2922 MS: 5 ShuffleBytes-InsertByte-ChangeBinInt-ShuffleBytes-EraseBytes-
#27845827	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 248623 rss: 42Mb L: 199/2922 MS: 2 CopyPart-EraseBytes-
#28915099	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 249268 rss: 42Mb L: 248/2922 MS: 2 CopyPart-EraseBytes-
#29411957	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 249253 rss: 42Mb L: 189/2922 MS: 3 EraseBytes-CMP-CopyPart- DE: "\001\000\000\000"-
#29669155	REDUCE cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 249320 rss: 42Mb L: 974/2922 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\012\000"-
#29919450	DONE   cov: 247 ft: 694 corp: 134/29Kb lim: 4096 exec/s: 247268 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377-" # Uses: 52210
"\000\000\000\000\000\000\000\000" # Uses: 52585
"\035\000\000\000\000\000\000\000" # Uses: 52120
"\000\000" # Uses: 52671
"\001\000\000\000\000\000\000\022" # Uses: 52693
"\377\377" # Uses: 52071
"\001\000\000\000\000\000\000\000" # Uses: 52400
"\000\000\000\000\000\000\000\033" # Uses: 52390
"\000\000\000\004" # Uses: 52171
"\000\000\000\000\000\000\000\364" # Uses: 52191
"\001\000\000\000\000\000\000\002" # Uses: 52156
"\000\000\000x" # Uses: 51964
"\003www\006google\003com\000\000\001\000\001" # Uses: 51931
"\010\000\000\000" # Uses: 52004
"\011\000\000\000" # Uses: 52330
"\007\000" # Uses: 52276
"\377\377\377\377\377\377\377\211" # Uses: 52350
"\000\000\000\000\000\000\000\376" # Uses: 52011
"\376\377\377\377" # Uses: 51695
"\003www\006gooc\224\240\003com\000\000\001\000\001" # Uses: 51580
"\000\000\001\000\001" # Uses: 51929
"\000\000\000\003" # Uses: 51568
"\376\377\377\177" # Uses: 51489
"\012\000" # Uses: 51984
"\000\000\000\226" # Uses: 51583
"\003www\006go\003www\006google\003com\000\000\001\000\001" # Uses: 50608
"\012\000\000\000\000\000\000\000" # Uses: 51640
"u\000\000\000" # Uses: 51242
"\004name\003www\006google\003com\000\000\001\000\001" # Uses: 50122
"\004name\0042est\000\000\034\000\001" # Uses: 51024
"\222\377\377\377" # Uses: 51436
"\377\377\377\377" # Uses: 50995
"\377\000\000\000\000\000\000\000" # Uses: 51001
"\001\000\000\000\000\000\000\020" # Uses: 50892
"\000\000\000\000\000\000\000\366" # Uses: 51345
"\001\000\000\000\000\000\000&" # Uses: 50561
"\001\000\000\017" # Uses: 50930
"\003www\006googl)\003com\000\000\001\000\001" # Uses: 50356
"\001\012" # Uses: 51086
"\371\000\000\000\000\000\000\000" # Uses: 50589
"\225\000" # Uses: 50624
"\004name\004test\000\000\034\200\001\000\000)\020\000\000\000\000\000\000" # Uses: 49509
"\001\000\000\000\000\000\000\001" # Uses: 44312
"\376\377\377\360" # Uses: 42784
"\001\020" # Uses: 40946
"\004name\004test\000\000\034\000\001" # Uses: 40350
"\001\000\000\000\000\000\000\004" # Uses: 40586
"\004name\004dest\000\000\034\000\001" # Uses: 39947
"\003www\007\006google\003com\000\000\001\000\001" # Uses: 39615
"\001\000\000\003" # Uses: 39707
"\000\000\000\000\000\000\000\003" # Uses: 36263
"\000\010" # Uses: 36510
"\000\000\000\313" # Uses: 33364
"\002\000\000\000\000\000\000\000" # Uses: 29962
"\377\377\377\225" # Uses: 28392
"\377F" # Uses: 25109
"\003www\006g@ogle\003com\000\000\001\000\001" # Uses: 17671
"\001\000\000\000" # Uses: 15131
"\001\010" # Uses: 9182
"\377\377\377\377\377\377\377Q" # Uses: 6975
###### End of recommended dictionary. ######
Done 29919450 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.IHEoKRYKuz corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.0emrP6B7QZ corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 122
```
#13915264	REDUCE cov: 101 ft: 286 corp: 68/2204b lim: 4096 exec/s: 1070404 rss: 42Mb L: 294/294 MS: 2 ChangeByte-EraseBytes-
#13928246	REDUCE cov: 101 ft: 286 corp: 68/2164b lim: 4096 exec/s: 1071403 rss: 42Mb L: 254/254 MS: 2 ChangeBinInt-EraseBytes-
#13934547	REDUCE cov: 101 ft: 286 corp: 68/2143b lim: 4096 exec/s: 1071888 rss: 42Mb L: 196/254 MS: 1 EraseBytes-
#13938114	REDUCE cov: 101 ft: 286 corp: 68/2129b lim: 4096 exec/s: 1072162 rss: 42Mb L: 240/240 MS: 2 ChangeBinInt-EraseBytes-
#13946203	REDUCE cov: 101 ft: 286 corp: 68/2082b lim: 4096 exec/s: 1072784 rss: 42Mb L: 193/196 MS: 4 ChangeBinInt-ChangeBit-CrossOver-EraseBytes-
#13967434	REDUCE cov: 101 ft: 286 corp: 68/2069b lim: 4096 exec/s: 1074418 rss: 42Mb L: 183/193 MS: 1 EraseBytes-
#13970872	REDUCE cov: 101 ft: 286 corp: 68/2027b lim: 4096 exec/s: 1074682 rss: 42Mb L: 151/183 MS: 3 InsertRepeatedBytes-CopyPart-EraseBytes-
#13975289	REDUCE cov: 101 ft: 286 corp: 68/1978b lim: 4096 exec/s: 1075022 rss: 42Mb L: 134/151 MS: 2 ChangeBinInt-EraseBytes-
#14001535	REDUCE cov: 101 ft: 287 corp: 69/2151b lim: 4096 exec/s: 1077041 rss: 42Mb L: 173/173 MS: 1 CrossOver-
#14022201	REDUCE cov: 101 ft: 287 corp: 69/2147b lim: 4096 exec/s: 1078630 rss: 42Mb L: 169/169 MS: 1 EraseBytes-
#14205887	REDUCE cov: 101 ft: 287 corp: 69/2132b lim: 4096 exec/s: 1092760 rss: 42Mb L: 154/154 MS: 1 EraseBytes-
#14235489	REDUCE cov: 101 ft: 287 corp: 69/2125b lim: 4096 exec/s: 1095037 rss: 42Mb L: 147/151 MS: 2 CMP-EraseBytes- DE: "\012\000\000\000\000\000\000\000"-
#14260125	REDUCE cov: 101 ft: 287 corp: 69/2118b lim: 4096 exec/s: 1096932 rss: 42Mb L: 144/147 MS: 1 EraseBytes-
#14314204	REDUCE cov: 101 ft: 287 corp: 69/2117b lim: 4096 exec/s: 1101092 rss: 42Mb L: 146/146 MS: 4 ShuffleBytes-ChangeASCIIInt-PersAutoDict-EraseBytes- DE: "\000\006"-
#14325345	REDUCE cov: 101 ft: 287 corp: 69/2114b lim: 4096 exec/s: 1101949 rss: 42Mb L: 131/146 MS: 1 EraseBytes-
#14347601	REDUCE cov: 101 ft: 287 corp: 69/2112b lim: 4096 exec/s: 1103661 rss: 42Mb L: 128/146 MS: 1 EraseBytes-
#14437103	REDUCE cov: 101 ft: 289 corp: 70/2258b lim: 4096 exec/s: 1110546 rss: 42Mb L: 146/146 MS: 2 ChangeByte-CrossOver-
#14489335	REDUCE cov: 101 ft: 289 corp: 70/2254b lim: 4096 exec/s: 1114564 rss: 42Mb L: 142/146 MS: 2 ChangeByte-EraseBytes-
#14491071	REDUCE cov: 101 ft: 289 corp: 70/2243b lim: 4096 exec/s: 1114697 rss: 42Mb L: 135/144 MS: 1 EraseBytes-
#14508900	REDUCE cov: 101 ft: 289 corp: 70/2239b lim: 4096 exec/s: 1036350 rss: 42Mb L: 131/144 MS: 1 EraseBytes-
#14605961	REDUCE cov: 101 ft: 289 corp: 70/2238b lim: 4096 exec/s: 1043282 rss: 42Mb L: 127/144 MS: 1 EraseBytes-
#14607587	REDUCE cov: 101 ft: 289 corp: 70/2237b lim: 4096 exec/s: 1043399 rss: 42Mb L: 30/144 MS: 1 EraseBytes-
#14615080	REDUCE cov: 101 ft: 289 corp: 70/2235b lim: 4096 exec/s: 1043934 rss: 42Mb L: 140/144 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#14645046	REDUCE cov: 101 ft: 289 corp: 70/2229b lim: 4096 exec/s: 1046074 rss: 42Mb L: 138/140 MS: 1 EraseBytes-
#14687242	REDUCE cov: 101 ft: 289 corp: 70/2225b lim: 4096 exec/s: 1049088 rss: 42Mb L: 136/138 MS: 1 EraseBytes-
#14761473	REDUCE cov: 101 ft: 289 corp: 70/2221b lim: 4096 exec/s: 1054390 rss: 42Mb L: 134/136 MS: 1 EraseBytes-
#15001319	REDUCE cov: 101 ft: 289 corp: 70/2216b lim: 4096 exec/s: 1071522 rss: 42Mb L: 129/136 MS: 1 EraseBytes-
#15175085	REDUCE cov: 101 ft: 289 corp: 70/2212b lim: 4096 exec/s: 1083934 rss: 42Mb L: 127/136 MS: 1 EraseBytes-
#15390708	REDUCE cov: 101 ft: 289 corp: 70/2211b lim: 4096 exec/s: 1099336 rss: 42Mb L: 17/136 MS: 3 ChangeBinInt-EraseBytes-PersAutoDict- DE: "\000\006"-
#15398050	REDUCE cov: 101 ft: 289 corp: 70/2207b lim: 4096 exec/s: 1099860 rss: 42Mb L: 13/136 MS: 2 ChangeBit-EraseBytes-
#15402701	REDUCE cov: 101 ft: 289 corp: 70/2206b lim: 4096 exec/s: 1100192 rss: 42Mb L: 12/136 MS: 1 EraseBytes-
#15499168	REDUCE cov: 101 ft: 289 corp: 70/2204b lim: 4096 exec/s: 1033277 rss: 42Mb L: 10/136 MS: 2 EraseBytes-ChangeBit-
#15672079	REDUCE cov: 101 ft: 289 corp: 70/2203b lim: 4096 exec/s: 1044805 rss: 42Mb L: 135/135 MS: 1 EraseBytes-
#15704080	REDUCE cov: 101 ft: 289 corp: 70/2195b lim: 4096 exec/s: 1046938 rss: 42Mb L: 127/132 MS: 1 EraseBytes-
#16234601	REDUCE cov: 101 ft: 306 corp: 71/2322b lim: 4096 exec/s: 1082306 rss: 42Mb L: 127/132 MS: 1 CopyPart-
#16561287	NEW    cov: 101 ft: 307 corp: 72/2449b lim: 4096 exec/s: 1035080 rss: 42Mb L: 127/132 MS: 1 CopyPart-
#16709968	REDUCE cov: 101 ft: 307 corp: 72/2447b lim: 4096 exec/s: 1044373 rss: 42Mb L: 129/132 MS: 1 EraseBytes-
#16777216	pulse  cov: 101 ft: 307 corp: 72/2447b lim: 4096 exec/s: 1048576 rss: 42Mb
#18482049	REDUCE cov: 101 ft: 307 corp: 72/2446b lim: 4096 exec/s: 1026780 rss: 42Mb L: 128/132 MS: 1 EraseBytes-
#20617795	REDUCE cov: 101 ft: 307 corp: 72/2445b lim: 4096 exec/s: 1030889 rss: 42Mb L: 128/132 MS: 1 EraseBytes-
#23590317	REDUCE cov: 101 ft: 307 corp: 72/2443b lim: 4096 exec/s: 1025665 rss: 42Mb L: 5/132 MS: 2 CrossOver-EraseBytes-
#27217929	REDUCE cov: 101 ft: 307 corp: 72/2442b lim: 4096 exec/s: 1008071 rss: 42Mb L: 6/132 MS: 2 ChangeBit-EraseBytes-
#27649791	REDUCE cov: 101 ft: 307 corp: 72/2441b lim: 4096 exec/s: 1024066 rss: 42Mb L: 9/132 MS: 2 EraseBytes-ChangeBinInt-
#29785044	REDUCE cov: 101 ft: 307 corp: 72/2440b lim: 4096 exec/s: 1027070 rss: 42Mb L: 8/132 MS: 3 PersAutoDict-EraseBytes-ChangeBit- DE: "\000\006"-
#29788945	REDUCE cov: 101 ft: 311 corp: 73/2448b lim: 4096 exec/s: 1027205 rss: 42Mb L: 8/132 MS: 1 CopyPart-
#29889606	REDUCE cov: 101 ft: 311 corp: 73/2447b lim: 4096 exec/s: 1030676 rss: 42Mb L: 127/132 MS: 1 EraseBytes-
#31573497	REDUCE cov: 101 ft: 311 corp: 73/2446b lim: 4096 exec/s: 1018499 rss: 42Mb L: 127/132 MS: 1 EraseBytes-
#33554432	pulse  cov: 101 ft: 311 corp: 73/2446b lim: 4096 exec/s: 1016800 rss: 42Mb
#33897300	REDUCE cov: 101 ft: 311 corp: 73/2438b lim: 4096 exec/s: 1027190 rss: 42Mb L: 57/132 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#46624473	REDUCE cov: 101 ft: 311 corp: 73/2428b lim: 4096 exec/s: 1013575 rss: 42Mb L: 8/132 MS: 3 ChangeByte-EraseBytes-EraseBytes-
#48588705	NEW    cov: 101 ft: 315 corp: 74/2555b lim: 4096 exec/s: 1012264 rss: 42Mb L: 127/132 MS: 2 ShuffleBytes-CrossOver-
#49106925	REDUCE cov: 101 ft: 315 corp: 74/2551b lim: 4096 exec/s: 1023060 rss: 42Mb L: 9/132 MS: 5 CrossOver-InsertByte-ShuffleBytes-EraseBytes-EraseBytes-
#49127603	REDUCE cov: 101 ft: 315 corp: 74/2550b lim: 4096 exec/s: 1023491 rss: 42Mb L: 8/132 MS: 3 EraseBytes-ChangeByte-InsertByte-
#60955642	REDUCE cov: 101 ft: 315 corp: 74/2542b lim: 4096 exec/s: 1015927 rss: 42Mb L: 7/132 MS: 3 EraseBytes-ChangeBinInt-EraseBytes-
#63588336	REDUCE cov: 101 ft: 315 corp: 74/2540b lim: 4096 exec/s: 1009338 rss: 42Mb L: 5/132 MS: 3 EraseBytes-EraseBytes-ShuffleBytes-
#64793929	REDUCE cov: 101 ft: 315 corp: 74/2539b lim: 4096 exec/s: 1012405 rss: 42Mb L: 20/132 MS: 3 ChangeBit-EraseBytes-ShuffleBytes-
#67108864	pulse  cov: 101 ft: 315 corp: 74/2539b lim: 4096 exec/s: 1016800 rss: 42Mb
#77438714	REDUCE cov: 101 ft: 315 corp: 74/2538b lim: 4096 exec/s: 1018930 rss: 42Mb L: 22/132 MS: 5 ChangeBinInt-ChangeBit-ChangeBit-PersAutoDict-EraseBytes- DE: "\000\006"-
#78822558	REDUCE cov: 101 ft: 315 corp: 74/2537b lim: 4096 exec/s: 1023669 rss: 42Mb L: 10/132 MS: 4 ChangeBit-CrossOver-CrossOver-EraseBytes-
#83957230	REDUCE cov: 101 ft: 315 corp: 74/2535b lim: 4096 exec/s: 1023868 rss: 42Mb L: 6/132 MS: 2 EraseBytes-CrossOver-
#87948953	REDUCE cov: 101 ft: 315 corp: 74/2534b lim: 4096 exec/s: 1022662 rss: 42Mb L: 5/132 MS: 3 EraseBytes-InsertByte-ChangeBinInt-
#89568681	REDUCE cov: 101 ft: 315 corp: 74/2533b lim: 4096 exec/s: 1029525 rss: 42Mb L: 4/132 MS: 3 EraseBytes-InsertByte-ChangeBit-
#92029653	REDUCE cov: 101 ft: 315 corp: 74/2529b lim: 4096 exec/s: 1022551 rss: 42Mb L: 4/132 MS: 2 EraseBytes-ChangeBit-
#97800383	REDUCE cov: 101 ft: 315 corp: 74/2527b lim: 4096 exec/s: 1029477 rss: 42Mb L: 8/132 MS: 5 ChangeBinInt-EraseBytes-PersAutoDict-ChangeBit-CrossOver- DE: "\200\000\000\300"-
#116194015	NEW    cov: 101 ft: 319 corp: 75/2654b lim: 4096 exec/s: 1028265 rss: 42Mb L: 127/132 MS: 2 CopyPart-CopyPart-
#121977642	REDUCE cov: 101 ft: 319 corp: 75/2648b lim: 4096 exec/s: 1033708 rss: 42Mb L: 16/132 MS: 2 ChangeBinInt-EraseBytes-
#124466107	DONE   cov: 101 ft: 319 corp: 75/2648b lim: 4096 exec/s: 1028645 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 1217757
" \000\000\020" # Uses: 1217224
"\200\000\000\300" # Uses: 1218792
"!\000\000\020" # Uses: 1217596
"\001\000\000\000" # Uses: 1218553
"\000\006" # Uses: 1214021
"\017\000\000 " # Uses: 1186425
"\006\000\000\000" # Uses: 1078150
"5\000\000\000\000\000\000\000" # Uses: 1004155
"\012\000\000\000\000\000\000\000" # Uses: 998129
###### End of recommended dictionary. ######
Done 124466107 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.0emrP6B7QZ corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.FNtAQ7IuY2 corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\004\222I$\222I$\222" # Uses: 993
"\001\252\252\252\252\252\252\252" # Uses: 1024
"\000\000\000\000\000\000\000\030" # Uses: 1005
"\030\000\000\000\000\000\000\000" # Uses: 990
"\377\340\000\004" # Uses: 955
"\001\000\000^" # Uses: 931
"8\000" # Uses: 939
"\014\000\000\000\000\000\000\000" # Uses: 931
"\030\001\000\000\000\000\000\000" # Uses: 901
"\006\000" # Uses: 863
"P\000\000\000" # Uses: 827
"\000\000\000\000\000\000\000\012" # Uses: 837
"\377\377\377\377\377\377\377+" # Uses: 805
"\377\377\367\377" # Uses: 839
"\001\000@\377" # Uses: 841
"\377\003" # Uses: 829
"\377\377\000\000" # Uses: 899
"\001\000\000\000\000\000\000\005" # Uses: 815
"\037\000" # Uses: 771
")\000" # Uses: 803
"\377\377\377\030" # Uses: 812
"K\000" # Uses: 744
"\016\000" # Uses: 694
"\027\000\000\000" # Uses: 742
"\000\000\000\000\000\000\000\314" # Uses: 738
"\000\000\000\000\000\000\000\031" # Uses: 679
"\000\000\000\000\000\000\001\006" # Uses: 654
"\000\000\374\233" # Uses: 683
"^\001\000\000\000\000\000\000" # Uses: 664
"\377\005\277\027" # Uses: 654
"\377\377\377\377" # Uses: 627
"\001\000\000\000\000\000\001>" # Uses: 607
"\000\000\000\000\000\000\001J" # Uses: 569
"\000\037" # Uses: 616
";\000" # Uses: 589
"\003\000\000\000\000\000\000\000" # Uses: 568
"\377\377\377\377\377\377\377\003" # Uses: 565
"\003\000\000\000\000\000\000\200" # Uses: 565
"\005UUUUUUV" # Uses: 539
"\000\000\000\000\000\000\000\017" # Uses: 548
"\001\000\000\000\000\000\000\001" # Uses: 480
"@\000\000\000\000\000\000\000" # Uses: 518
"\377\001" # Uses: 457
"\000\012" # Uses: 524
"\001\000\000\000\000\000\0004" # Uses: 442
"\277\000\000\000\000\000\000\000" # Uses: 495
"\000\011" # Uses: 439
"\027\000\000\000\000\000\000\000" # Uses: 428
"S\000\000\000\000\000\000\000" # Uses: 401
"\377\377\377\377\377\377\027\000" # Uses: 408
"\031\000\000\000\000\000\000\000" # Uses: 439
"\001\001" # Uses: 415
")\000\000\000\000\000\000\000" # Uses: 427
"\000\000\000\000" # Uses: 443
"`\000\000\000" # Uses: 396
"UUUUUUU\005" # Uses: 400
"L\000\000\000\000\000\000\000" # Uses: 399
"\377\377\377\377\377\377\032\360" # Uses: 361
"K\000\000\000" # Uses: 354
"\024\005\000\000\000\000\000\000" # Uses: 351
"\000\020" # Uses: 340
"\370\377\377\377\377\377\377\177" # Uses: 281
"\000\000\000L" # Uses: 273
"\001\000\000\004" # Uses: 272
"\001\001\000\000\000\000\000\000" # Uses: 282
"\000\000\000\000\000\000\000\004" # Uses: 253
"\000X" # Uses: 242
"\001\000\000\000\000\000\000\200" # Uses: 213
"\003\000\000\000" # Uses: 191
"X\003\000\000\000\000\000\000" # Uses: 175
"\377\313" # Uses: 169
"\377\377\3775" # Uses: 144
"\252\252\252\252\252\252\252\002" # Uses: 105
"\022\000\000\000" # Uses: 87
"\024\000" # Uses: 67
".\000\000\000\000\000\000\000" # Uses: 10
"\001\000\300\377" # Uses: 4
"\377\025" # Uses: 3
###### End of recommended dictionary. ######
Done 1611485 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.FNtAQ7IuY2 corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.88b3itklza corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\006" # Uses: 324
"\005\005\005\005\015" # Uses: 288
"\177\377\377\377\377\377\377\370" # Uses: 311
"\030\001\000\000\000\000\000\000" # Uses: 307
"\003\000\000\000\000\000\000\000" # Uses: 294
"\\\000\000\000" # Uses: 289
"\005\005\007\007\007" # Uses: 298
"\035\000\000\000\000\000\000\000" # Uses: 272
"\016\000\000\000\000\000\000\000" # Uses: 267
"\300\000\000\000\000\000\000\000" # Uses: 306
"\177\000" # Uses: 265
"\017\000" # Uses: 286
"\377\377\377~" # Uses: 259
"\005\005\005\005" # Uses: 302
"\022\000\000\000\000\000\000\000" # Uses: 263
"\001\000\000\000\000\024\203E" # Uses: 257
"\000\000\000\000\000\000\000)" # Uses: 242
"#\005\005\005\005" # Uses: 278
"\377\377\377\377\377\377\377\002" # Uses: 243
"l\000" # Uses: 238
"\011\011\367\372\011\011\000\000\000" # Uses: 239
"\377\377\377\177" # Uses: 243
"\011\011\000\000\000\000\000\000\000" # Uses: 232
"\011\011\011\011\010\011\000\000\000" # Uses: 238
"\000\000\000\000\000\000\000 " # Uses: 226
"\005\004\005\005E" # Uses: 210
"T\000\000\000" # Uses: 228
"U\000\000\000" # Uses: 201
"\005\005\005\000\000" # Uses: 214
"\005\005\004\005\005" # Uses: 231
"AAAAAAAAAAe=9\000AAAAAAAAAAAAAAAAAAAAA\026A!\000\000\000\000\000\000\000AAAA" # Uses: 191
"\001\000\000\000\000\000\000c" # Uses: 212
"\001\000\000\000\0004\361\320" # Uses: 229
"[\000" # Uses: 215
"\000\000\000\000\000\000\000\033" # Uses: 187
"\225\000\000\000\000\000\000\000" # Uses: 200
"\035\03511111111111" # Uses: 167
"/\000\000\000\000\000\000\000" # Uses: 160
"///ate\377\000\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\375\377\377\377" # Uses: 146
"UUUUUUU\005" # Uses: 133
"\377\377\007@" # Uses: 150
"\006\000\000\000\000\000\000\000" # Uses: 149
"\004\005\005\005\005" # Uses: 151
"\005\005\005\335\335" # Uses: 127
"\011\000\000\000\000\000\000\000\000" # Uses: 118
"\005\005\001/\011" # Uses: 127
"\000\000\000\000\000\000\000\000\000" # Uses: 105
"\000\000\300\377" # Uses: 108
"#\000\000\000\000\000\000\000" # Uses: 113
"\005\000\000\000" # Uses: 116
"\001I$\222I$\222I" # Uses: 107
"\001\000\000\000\000\000\000\004" # Uses: 116
"\013\013\013\013\013\013\013\013\013\013\013" # Uses: 96
"\377\377\377\013" # Uses: 97
"\001\012" # Uses: 69
"\377\377\377\377\377\377\377\223" # Uses: 93
"\000\000\000\000\000\000\000\022" # Uses: 83
"?\000\000\000\000\000\000\000" # Uses: 90
"\000\027" # Uses: 93
"\001\000\000\233" # Uses: 85
"\001\000\000\000\000\000\000\312" # Uses: 67
"\003\350\272.\213\242\350\272" # Uses: 74
"\377\377\377\377\377\377\3770" # Uses: 56
" \376\307\377" # Uses: 65
"\001s" # Uses: 38
"\340\377\377\377\377\377\377\377" # Uses: 40
"\005\004\005\005\005" # Uses: 68
"\017\000\000\000\000\000\000\000" # Uses: 51
"\005\005\005\015\005" # Uses: 44
"\005\005\005\005\002\011\011\011\011" # Uses: 32
"\377\377\377\377\377\377\377\007" # Uses: 37
"W\000\000\000" # Uses: 47
"\377\377\377\377\377\377\000&" # Uses: 38
"\377\007" # Uses: 28
"2\011_\011\011\011\011\011\377" # Uses: 9
"\377\377\377\014" # Uses: 12
"\005m\003\005h" # Uses: 13
"\001\017" # Uses: 16
###### End of recommended dictionary. ######
Done 1343488 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.88b3itklza corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.VYYQ9ewB8Y corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\002\000p" # Uses: 761
"\002\000\000\000\000\000\000\000" # Uses: 732
"\006\000\000\000\000\000\000\000" # Uses: 745
"\373\000,\000" # Uses: 785
"\001\000\005\356" # Uses: 789
"\000\000\021\024" # Uses: 730
"\001\000\000\000\000\000\000\017" # Uses: 717
"\343\376\377\000" # Uses: 698
"\007\225" # Uses: 745
"\000\000\000\000\000\000\000`" # Uses: 749
"\001\000\000\000\000\000\000\000" # Uses: 732
"\000\000\377\374" # Uses: 778
"\377\377\377\377\377\377\377\011" # Uses: 739
"\000\000\000\000\000\000\000\033" # Uses: 752
"\307fu\000" # Uses: 739
"^\000\000\000\000\000\000\000" # Uses: 707
"\007\356" # Uses: 638
"x\001\000\000\000\000\000\000" # Uses: 741
"\377\377\003\317" # Uses: 689
"\001\000" # Uses: 713
"\377\377[\367" # Uses: 644
"\377\377\377\377\377\377\377\002" # Uses: 608
"\000\000\000\000\000\000\000R" # Uses: 728
"\377\377\377\377\377\377\007\030" # Uses: 656
"\265\016\000\000\000\000\000\000" # Uses: 600
"\001\000\000\000\000\000\000\020" # Uses: 628
"\357\377-\000" # Uses: 615
"\010\030" # Uses: 628
"\205\333:HT*\000\000" # Uses: 606
"\000\000\000\000\000\000\000\013" # Uses: 582
"m\003\000\000" # Uses: 598
"\006\000" # Uses: 583
"\377\001b\017" # Uses: 588
"+ " # Uses: 561
"\001\000\000\000\000\000\000\012" # Uses: 492
"\377]" # Uses: 519
"<\000" # Uses: 531
"\016\002\000\000\000\000\000\000" # Uses: 517
"z\000\000\000\000\000\000\000" # Uses: 535
"\276\313\314\000" # Uses: 545
"\377\377\377\377\377\377\377Y" # Uses: 541
"\204xd\000" # Uses: 495
"\001\000\000\000\000\000\000\004" # Uses: 521
"\377\377\377\377\377\377\377\000" # Uses: 501
"\000\035\035\006" # Uses: 476
"\277\004\000\000" # Uses: 475
"z\003" # Uses: 447
"\001\000\000\011" # Uses: 469
"\000\000\000\000\000\000\000\007" # Uses: 479
"\325\001\000\000\000\000\000\000" # Uses: 404
"\000\000\000\000\000\000\000x" # Uses: 407
"\000\200\007\374" # Uses: 363
"\037ed\000" # Uses: 349
"\357\017\000\000" # Uses: 325
"\377\327\330z" # Uses: 313
"`\001\000\000\000\000\000\000" # Uses: 322
"\012\000\000\000" # Uses: 324
"\377\377\377\377" # Uses: 311
"\232\000" # Uses: 321
"\337\000\000\000" # Uses: 317
"\334\032\033\000" # Uses: 237
"\307g\020\000" # Uses: 231
"\377\003" # Uses: 221
"o\000\000\000\000\000\000\000" # Uses: 247
"\001-\376\333" # Uses: 248
"\367\000" # Uses: 232
"}\000" # Uses: 221
"*\000\000\000\000\000\000\000" # Uses: 223
"\377\225\2265" # Uses: 204
"\004\000\000\000\000\000\000\000" # Uses: 201
"\000\002" # Uses: 181
"l\010\000\000" # Uses: 159
"\224/\000\000" # Uses: 123
"\001\374" # Uses: 136
"#\370\377\000" # Uses: 127
"\021\254" # Uses: 108
"\335\016\000\000\000\000\000\000" # Uses: 101
"\246\372\377\000" # Uses: 61
###### End of recommended dictionary. ######
Done 1455452 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.VYYQ9ewB8Y corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.DztqwVmqW2 corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\020\377\377\377\377\377\377\377" # Uses: 480
"\321\000\000\000\000\000\000\000" # Uses: 518
"*\000" # Uses: 520
"\377\015" # Uses: 448
"\030.\000\000" # Uses: 468
"\000\000\000\004" # Uses: 475
"\001\000\005\365" # Uses: 431
"\272\005" # Uses: 433
"P\002" # Uses: 452
"\011\000" # Uses: 484
"\377\377\377\377\377\377\377{" # Uses: 464
"\000\000\000\000\000\000\000I" # Uses: 439
"\377\377\004\220" # Uses: 450
"1\000" # Uses: 420
"\001\000\000\006" # Uses: 397
"\000\027" # Uses: 415
"\326\004" # Uses: 358
"\003\000\000\000\000\000\000\000" # Uses: 409
"\001\000\000\000\000\000\000\030" # Uses: 388
"\377\377\023~" # Uses: 329
"\010\000\000\000\000\000\000\000" # Uses: 383
"T\000\000\000\000\000\000\000" # Uses: 388
"\001\000\000\000\000\000\0008" # Uses: 393
"\000\000\000\003" # Uses: 359
"\0016" # Uses: 385
"\000\000\000\000\000\000\000\005" # Uses: 325
"9\000" # Uses: 328
"\005\360" # Uses: 362
"\004\266" # Uses: 370
"\003V" # Uses: 353
"5\000\000\000\000\000\000\000" # Uses: 313
"\317\003" # Uses: 338
"\377\377\004\372" # Uses: 300
"\025\000" # Uses: 271
"0\000" # Uses: 306
"\203\000\000\000\000\000\000\000" # Uses: 356
"\000\000\005t" # Uses: 274
"\246\000\000\000\000\000\000\000" # Uses: 292
"\235\036" # Uses: 257
"\001\000\005\220" # Uses: 262
"\000\274" # Uses: 241
"\001\000\000\000\000\000\000\004" # Uses: 229
"\211\015" # Uses: 232
"\263\004\000\000" # Uses: 245
"\001\000\000\000\000\000\000\373" # Uses: 225
"\000\000\000\000\000\000\000O" # Uses: 230
"\232\000\000\000\000\000\000\000" # Uses: 227
"\000\000\000 " # Uses: 228
"\001\000\000\017" # Uses: 241
"\272\002\000\000" # Uses: 213
"\247\005\000\000" # Uses: 226
"\377\377\377\377\377\377\377k" # Uses: 213
"\222\015\000\000" # Uses: 199
"\001\000\000\000\000\000\000\013" # Uses: 195
"/\323" # Uses: 160
"\000\000\000\000\000\000\000Z" # Uses: 181
"\015\377" # Uses: 169
"\001\000\000\000\000\000\000\\" # Uses: 141
">\005" # Uses: 159
"\013\000\000\000" # Uses: 146
"J\000\000\000" # Uses: 165
"UnknownFramePayload 9" # Uses: 104
"\377\377\377\377\377\377\377\035" # Uses: 131
"\000\000\000\000\000\000\005\327" # Uses: 110
"\374\001\000\000" # Uses: 93
"\004l" # Uses: 107
"\001\000\000\000\000\000\000\221" # Uses: 100
"\035\000" # Uses: 79
"\216\000\000\000" # Uses: 70
"\034\000\000\000" # Uses: 81
"\000\000\000\000\000\000\000\221" # Uses: 71
"\001\021" # Uses: 70
"\001\036" # Uses: 47
"\367\005" # Uses: 32
"\001\000\025\311" # Uses: 28
"\254\252\252\252\252\252\252\002" # Uses: 20
"\000\000\000\000\000\000\0002" # Uses: 1
"\000\000\000\000\000\000\000\024" # Uses: 0
###### End of recommended dictionary. ######
Done 2955456 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.DztqwVmqW2 corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.9hPaN4gcgW corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#13267691	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125166 rss: 42Mb L: 83/2441 MS: 5 CopyPart-CrossOver-ChangeByte-InsertByte-EraseBytes-
#13340437	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125853 rss: 42Mb L: 32/2441 MS: 1 EraseBytes-
#13369445	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 126126 rss: 42Mb L: 244/2441 MS: 3 EraseBytes-ShuffleBytes-CopyPart-
#13463521	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125827 rss: 42Mb L: 349/2441 MS: 1 EraseBytes-
#13480627	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125987 rss: 42Mb L: 1279/2441 MS: 1 EraseBytes-
#13633480	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125077 rss: 42Mb L: 141/2441 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#13730851	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125971 rss: 42Mb L: 346/2441 MS: 1 EraseBytes-
#13742172	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 126074 rss: 42Mb L: 125/2441 MS: 1 EraseBytes-
#13761270	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125102 rss: 42Mb L: 117/2441 MS: 3 CMP-ChangeByte-EraseBytes- DE: "\030\000"-
#13806613	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125514 rss: 42Mb L: 957/2441 MS: 3 ChangeASCIIInt-CopyPart-EraseBytes-
#13912006	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125333 rss: 42Mb L: 35/2441 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#14032292	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125288 rss: 42Mb L: 345/2441 MS: 1 EraseBytes-
#14071343	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125636 rss: 42Mb L: 1271/2441 MS: 1 EraseBytes-
#14129744	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125041 rss: 42Mb L: 109/2441 MS: 1 EraseBytes-
#14168258	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125382 rss: 42Mb L: 344/2441 MS: 4 InsertByte-ChangeByte-ChangeBinInt-EraseBytes-
#14175630	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125448 rss: 42Mb L: 2094/2441 MS: 2 ChangeASCIIInt-EraseBytes-
#14268211	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125159 rss: 42Mb L: 101/2441 MS: 1 EraseBytes-
#14330702	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125707 rss: 42Mb L: 190/2441 MS: 1 EraseBytes-
#14517238	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125148 rss: 42Mb L: 93/2441 MS: 1 EraseBytes-
#14578170	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125673 rss: 42Mb L: 89/2441 MS: 2 ChangeBinInt-EraseBytes-
#14636876	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125101 rss: 42Mb L: 954/2441 MS: 1 EraseBytes-
#14649957	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125213 rss: 42Mb L: 255/2441 MS: 1 EraseBytes-
#14650619	REDUCE cov: 133 ft: 586 corp: 157/19Kb lim: 4096 exec/s: 125218 rss: 42Mb L: 20/2441 MS: 2 ChangeASCIIInt-EraseBytes-
#14676402	REDUCE cov: 133 ft: 587 corp: 158/19Kb lim: 4096 exec/s: 125439 rss: 42Mb L: 42/2441 MS: 3 CopyPart-CopyPart-EraseBytes-
#14697213	REDUCE cov: 133 ft: 587 corp: 158/19Kb lim: 4096 exec/s: 125617 rss: 42Mb L: 77/2441 MS: 1 EraseBytes-
#14807824	REDUCE cov: 133 ft: 587 corp: 158/19Kb lim: 4096 exec/s: 125490 rss: 42Mb L: 76/2441 MS: 1 EraseBytes-
#14809225	REDUCE cov: 133 ft: 587 corp: 158/19Kb lim: 4096 exec/s: 125501 rss: 42Mb L: 182/2441 MS: 1 EraseBytes-
#14937210	REDUCE cov: 133 ft: 587 corp: 158/19Kb lim: 4096 exec/s: 125522 rss: 42Mb L: 945/2441 MS: 5 PersAutoDict-InsertRepeatedBytes-ChangeASCIIInt-ChangeBit-EraseBytes- DE: "\000\000\000\000\000\000\000\001"-
#15032975	REDUCE cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 125274 rss: 42Mb L: 134/2441 MS: 5 EraseBytes-CMP-ChangeASCIIInt-ChangeByte-InsertRepeatedBytes- DE: "\000\000\000\000\000\0026\247"-
#15035590	REDUCE cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 125296 rss: 42Mb L: 2082/2441 MS: 5 CopyPart-CopyPart-ChangeBinInt-ShuffleBytes-EraseBytes-
#15037542	REDUCE cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 125312 rss: 42Mb L: 118/2441 MS: 2 ShuffleBytes-EraseBytes-
#15048455	REDUCE cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 125403 rss: 42Mb L: 939/2441 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#15098416	REDUCE cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 125820 rss: 42Mb L: 95/2441 MS: 1 EraseBytes-
#15100514	REDUCE cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 125837 rss: 42Mb L: 929/2441 MS: 3 EraseBytes-ChangeByte-CopyPart-
#15114875	REDUCE cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 125957 rss: 42Mb L: 53/2441 MS: 1 EraseBytes-
#15120465	DONE   cov: 134 ft: 588 corp: 159/19Kb lim: 4096 exec/s: 124962 rss: 42Mb
###### Recommended dictionary. ######
"\022\000\000\000\000\000\000\000" # Uses: 38392
"\000\000" # Uses: 39881
"\001\000\000\000\000\000\000'" # Uses: 38870
"\006\000\000\000\000\000\000\000" # Uses: 38161
"\377\377\377\377" # Uses: 39869
"\377\377\377\377\377\377\377\007" # Uses: 38362
"\001\000\000\000\000\000\000\000" # Uses: 38085
"\377\377" # Uses: 39515
"\377\377\377\377\377\377\377\377" # Uses: 38098
"\001\033" # Uses: 40022
"\022\000\000\000" # Uses: 39420
"\012\000\000\000\000\000\000\000" # Uses: 38396
"\377\377\377\020" # Uses: 39225
"\000\000\000\026" # Uses: 39360
"\001\000\000\000" # Uses: 38936
"\001\000" # Uses: 39083
"\000\000\000\000\000\000\000\001" # Uses: 37633
"\001\000\000\000\000\000\000E" # Uses: 37438
"\001\026" # Uses: 39144
"\377\377\377\377\377\377\377\030" # Uses: 37437
"\377\377\377\377\377\377\000\303" # Uses: 36721
"\033\000\000\000\000\000\000\000" # Uses: 36817
"^\000\000\000" # Uses: 38100
"\004\000\000\000\000\000\000\000" # Uses: 36425
"\001\000\000\000\000\000\002\320" # Uses: 36393
"\004\000" # Uses: 36271
"\000\000\000\036" # Uses: 34625
"8\000" # Uses: 34220
"\263\345\003\000\000\000\000\000" # Uses: 32319
"\000\316" # Uses: 30780
"\001\000\000\012" # Uses: 29839
"\177\012\000\000\000\000\000\000" # Uses: 28085
"\377\014" # Uses: 28438
"\000\001" # Uses: 27757
"\377\011" # Uses: 25127
"\207\000" # Uses: 23156
"\215\000" # Uses: 16106
"\376\377\377\377\377\377\377\007" # Uses: 12674
"\002\000\000\000\000\000\000\000" # Uses: 4433
"\030\000" # Uses: 3025
"\000\000\000\000\000\0026\247" # Uses: 161
###### End of recommended dictionary. ######
Done 15120465 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.9hPaN4gcgW corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.tY69TZroXt corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"\010\000\000\000" # Uses: 360
"mlent-len" # Uses: 371
"proxyate" # Uses: 329
"oo" # Uses: 334
"kkie" # Uses: 374
"nth" # Uses: 332
"\377\377\377\377\377\377\377\022" # Uses: 354
"\377\377\377\377\377\377\377\007" # Uses: 298
"\244\244\244\244ookie: foo=bao=\310bar" # Uses: 312
"trahttptrajsfe" # Uses: 277
"co~tent-lmngth" # Uses: 305
"trajsfer-enc" # Uses: 311
"enprcae" # Uses: 314
"\007\000\000\000" # Uses: 265
"\004\000\000\000\000\000\000\000" # Uses: 277
"co~tent-" # Uses: 289
"\001\000" # Uses: 309
"\177\377\377\377\377\377\377\377" # Uses: 263
"tent-lengt0" # Uses: 270
"kiioo" # Uses: 262
"\001\000\000\000\000\000\000\022" # Uses: 271
"trans" # Uses: 252
"sh" # Uses: 260
"\001\007" # Uses: 263
"trahttpkki" # Uses: 234
"\001\004" # Uses: 234
"\025\000\000\000" # Uses: 247
"\377\377\377\024" # Uses: 251
"kk" # Uses: 234
"co~tent-length" # Uses: 239
"proicate" # Uses: 222
"roxauicate" # Uses: 192
"\000r" # Uses: 193
"\377\377\377\003" # Uses: 206
"proi" # Uses: 176
"setset-cookie" # Uses: 202
"koxhent+ie" # Uses: 179
"se" # Uses: 174
"t-" # Uses: 178
"roxauica" # Uses: 169
"UUUUUUU\005" # Uses: 162
"t-coo" # Uses: 165
"coength" # Uses: 166
"ookei" # Uses: 151
"\314\302\272R" # Uses: 157
"sie" # Uses: 153
"traj" # Uses: 164
"\177\000\000\000" # Uses: 144
"proxy-aauth" # Uses: 145
"trahttpk" # Uses: 146
"\377\377\377\377\377\377\377{" # Uses: 130
"\252\252\252\252\252\252\252\012" # Uses: 130
"rka" # Uses: 110
"\377\377\377\377\377\377\377\017" # Uses: 119
"odin" # Uses: 120
"\002\000\000\000" # Uses: 104
"\372\377\377\377" # Uses: 100
"\325Qb\322" # Uses: 112
"\021\000\000\000" # Uses: 97
"TUUUUUU\005" # Uses: 90
"s_t-cookie" # Uses: 77
"trajsfer-edten" # Uses: 77
"\377\377\377\377\377\377\377\321" # Uses: 84
"ng" # Uses: 51
"\377\377\377\377\377\377\3772" # Uses: 68
"\217\236\003\263" # Uses: 71
"\376\377\377\377\377\377\377\177" # Uses: 57
"\354%\342\342" # Uses: 41
"co~tene" # Uses: 52
"t-cookie" # Uses: 50
"\001\000\000\021" # Uses: 38
"trajsfer" # Uses: 26
"\377\377\377\377\377\377\377\011" # Uses: 33
"\001\000\000\200" # Uses: 26
"\377\377\377\377\377\377\377(" # Uses: 26
"\377\377\377\377\377\377\377\032" # Uses: 16
"content-licate" # Uses: 10
"\227\001" # Uses: 1
###### End of recommended dictionary. ######
Done 1287982 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.tY69TZroXt corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.s4Ghc7vjLW corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"\026\332\343\252" # Uses: 1414
".\000\000\000\000\000\000\000" # Uses: 1421
"6`\310\031" # Uses: 1347
"0h 1" # Uses: 1333
"h n" # Uses: 1367
"hEncoding: chun2\001d" # Uses: 1270
"\377\377\377\377\377\377\377\205" # Uses: 1342
"tt01" # Uses: 1318
"h \307" # Uses: 1254
"\000\000\001." # Uses: 1230
"NJa6" # Uses: 1266
"\011\000\000\000\000\000\000\000" # Uses: 1173
"\000\000\000\000\000\000\000\000" # Uses: 1185
"\001\005U\254" # Uses: 1144
"\010H\366\216" # Uses: 1250
"4\015\016;" # Uses: 1205
"-~e:--;P\377\377@\377" # Uses: 1133
"\344\007\000\000" # Uses: 1185
")\001\000\000\000\000\000\000" # Uses: 1124
"\377\377;K" # Uses: 1054
"\340\206\302\025\366\374" # Uses: 1042
"\377\377\006\320" # Uses: 1083
"\377\377\377\377\377\377\377\007" # Uses: 1020
"-015v" # Uses: 1130
"y=\344\366\317" # Uses: 1035
"\376\377\377\177" # Uses: 1103
"\017\006\000\000\000\000\000\000" # Uses: 1068
"htar?h\2041=\344\366\374" # Uses: 979
"\237\21333zI :" # Uses: 966
"\013uuue\377\377" # Uses: 927
"\377\377\377\377\377\377\377\005" # Uses: 947
"hEncoding: #hun3\001d" # Uses: 897
"y=\344\366e" # Uses: 901
"h2." # Uses: 907
"\377\377\377\377\377\377\377?" # Uses: 902
"\377\377\377\002" # Uses: 876
"\022\000\000\000\000\000\000\000" # Uses: 841
"hEncoding: chun3\001d" # Uses: 878
"\376\377\377\377\377\377\377\003" # Uses: 835
"\377,L\377\377OJa6\377\377\377\377\377!\352,LL\377\377NJa6\377\377\377\377\377\377\377\377\377\377\377\377\377XT1\377,L\372\377OJa6\377\377\377\377\377!\352,LL \237\213t" # Uses: 677
"=C\366 \374y\344" # Uses: 805
"\006UUUUUUU" # Uses: 801
"ent-Lethg\016\001n" # Uses: 802
"P\323\357\024" # Uses: 823
"hEncoding: chun6\001d" # Uses: 663
"hEnc(ding: chun3\001d" # Uses: 649
"TTP/.5:" # Uses: 689
"\000\000\001-" # Uses: 711
"\377\377\377\377\377\377\377\027" # Uses: 652
"\010\000\000\000" # Uses: 643
"y=.1:" # Uses: 594
"\214\302\344\366\374" # Uses: 588
"\377\377\377\377\377\377\3774" # Uses: 564
"y=A\366\374" # Uses: 523
"\013     Co\010\377\377  \377\377 [    0" # Uses: 536
"\001\000\0014" # Uses: 603
"\377\377\377\377\377\377\377q" # Uses: 517
"\377\377\377\377\377\377\377<" # Uses: 524
"hat" # Uses: 499
"\024\336CU" # Uses: 463
"\002\252\252\252\252\252\252\252" # Uses: 438
".\001" # Uses: 412
"\377\377\377\377\377\377\037\000" # Uses: 369
"\013\011\011\011\011\011\011\011\325\011\011  \013e" # Uses: 367
"\377\"\365)" # Uses: 347
"\377\21253" # Uses: 314
"+\001" # Uses: 305
"\377\014\353\331" # Uses: 269
"hEBcoding: chun3\001d" # Uses: 239
"-000000000y=\344\366e00000000000612168532" # Uses: 209
"x1.1:" # Uses: 200
"\001\000\000\007" # Uses: 176
"\013\013\013\013\013\011\013\013\013\013  \011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011                              " # Uses: 161
"\1775\344\366\374" # Uses: 197
"\006\000\000\000" # Uses: 138
"\377\377\377\035" # Uses: 110
"y=\344\367\374" # Uses: 29
"O\000\000\000\000\000\000\000" # Uses: 18
###### End of recommended dictionary. ######
Done 3277924 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.s4Ghc7vjLW corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.A2wBd0IM01 corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\322" # Uses: 1467
"<\012\217n" # Uses: 1574
"\377\004" # Uses: 1487
"\006\000\000\000" # Uses: 1413
"\325\326*\211" # Uses: 1387
"\000\000\000\000\000\000\001%" # Uses: 1246
"\001\000\000\000\000\000\000\004" # Uses: 1306
"\000\002" # Uses: 1304
"\025\333;o" # Uses: 1336
"\252\252\252\252\252\252\252\012" # Uses: 1269
"\235\377\377\377" # Uses: 1256
"\322\000\000\000\000\000\000\000" # Uses: 1254
"\376\377\377\377\377\377\377\003" # Uses: 1212
"\001\000\000\000\000\000\000\200" # Uses: 1238
"\021\000\000\000\000\000\000\000" # Uses: 1126
"\377\377\377\377\377\377\377\003" # Uses: 1195
"\3776N\213" # Uses: 1091
"03" # Uses: 1157
"\004\000" # Uses: 1179
"\377\377\377\377\377\377\377/" # Uses: 1185
"\001\000\000\000\000\000\002_" # Uses: 1064
"\000\000\000\000\000\000\000\004" # Uses: 1088
")N\215\263" # Uses: 1070
"\012\000\000\000\000\000\000\000" # Uses: 1001
"\313\004\211\263" # Uses: 1018
"403#" # Uses: 943
"\001\006" # Uses: 903
"\252\253\000\210" # Uses: 945
"\001\001\000\000\000\000\000\000" # Uses: 928
"\377\377\377\377\377\377\377\177" # Uses: 966
"\377\377\377\377\377\377\015\310" # Uses: 983
"\001\000\000\000\000\000\000\022" # Uses: 943
"\255\011\2625" # Uses: 808
"\377\377\377\377\377\377\3771" # Uses: 818
"\377\377\377\377\377\377\001\375" # Uses: 885
"\004UUUUUUU" # Uses: 855
"\377\377\377\377\377\377\377\002" # Uses: 839
"\011\000" # Uses: 828
"\001\000\000\022" # Uses: 799
"h: 4" # Uses: 776
"ch" # Uses: 765
"\342}$\324" # Uses: 768
"b\216\220\022" # Uses: 780
"}U6\214" # Uses: 777
"\330\000\000\000\000\000\000\000" # Uses: 821
"\001\000\000\010" # Uses: 754
"3\261\351D" # Uses: 756
"\000\001" # Uses: 690
"\005\000\000\000\000\000\000\000" # Uses: 726
"02" # Uses: 624
"\376\377\376\216" # Uses: 600
"\022\000\000\000" # Uses: 614
"\226~\260\347" # Uses: 534
"\227\232\315\353" # Uses: 572
"\000\000\000\000\000\000@\000" # Uses: 456
":91.1 103 Earnsylit H" # Uses: 458
"VUUUUUU\005" # Uses: 481
"\023G\373\363" # Uses: 395
"J4\3364" # Uses: 363
"\306Uc\"" # Uses: 338
"\000\000\000\007" # Uses: 232
"\377\377\377\377\377\377\377\010" # Uses: 222
"\217\376\377\377" # Uses: 174
"\377\377\377\010" # Uses: 156
"\007\000\000\000\000\000\000\000" # Uses: 134
"\007\000" # Uses: 122
"\000\000\000\000\000\000\000\200" # Uses: 118
"\001\000\000\000\000\000\000\020" # Uses: 95
"\013\252\252\252\252\252\252\252" # Uses: 102
"\376\377\376\233" # Uses: 92
"04" # Uses: 63
"engt" # Uses: 48
"'N\215\263" # Uses: 50
"\262\321\276\314" # Uses: 34
"t-" # Uses: 29
"7$\250\016" # Uses: 29
"\322\317\012\250" # Uses: 25
"\377\377\377\003" # Uses: 1
###### End of recommended dictionary. ######
Done 1883980 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.A2wBd0IM01 corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.zHzBBD5Iao corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
#44701647	REDUCE cov: 349 ft: 1199 corp: 338/21Kb lim: 4096 exec/s: 375644 rss: 42Mb L: 23/557 MS: 1 EraseBytes-
#45465347	DONE   cov: 349 ft: 1199 corp: 338/21Kb lim: 4096 exec/s: 375746 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000" # Uses: 63711
"\376\377\377\377\377\377\377\377" # Uses: 62907
"\001\000" # Uses: 64086
"\000\000\000\000\000\000\000\003" # Uses: 63260
"\001\000\000\000\000\000\000\010" # Uses: 62969
"\000\000\000\000\000\000\000\004" # Uses: 63200
"\377\377\377\377" # Uses: 63852
"\377\377\377\377\377\377\377\021" # Uses: 62972
"\377\377" # Uses: 63455
"\000\000\000\000\000\000\000\000" # Uses: 63142
"\377\377\377\377\377\377\377\377" # Uses: 62919
"\377\002" # Uses: 64252
"\024\000\000\000\000\000\000\000" # Uses: 63170
"\001\000\000\000\000\000\000\001" # Uses: 62842
"\001\000\000\000\000\000\000*" # Uses: 63220
"\000\000\000\000\000\000\000\010" # Uses: 63272
"\377\377\377\377\377\377\3770" # Uses: 63071
"\003\000\000\000\000\000\000\000" # Uses: 63482
"\001\000\000\000" # Uses: 63439
"\377\377\377\377\377\377\377\376" # Uses: 63098
"\002\000\000\000\000\000\000\000" # Uses: 62741
"\001\000\000\000\000\000\000\000" # Uses: 62930
"\011\000\000\000\000\000\000\000" # Uses: 63399
"\000\000\000\000\000\000\000\020" # Uses: 62899
"\000\000" # Uses: 63362
"\001\000\000\003" # Uses: 62983
"\000\000\000\000\000\000\000\377" # Uses: 61872
"chjomium.orf" # Uses: 59449
"^\000\000\000\000\000\000\000" # Uses: 61840
"\001\000\000\001" # Uses: 62372
"chr\001\000\000\001m.orf" # Uses: 59199
"\001\000\000\000\000\000\000\276" # Uses: 61799
"chromium.org" # Uses: 59086
"\377\377\377\021" # Uses: 61537
".\000\000\000\000\000\000\000" # Uses: 60517
"'\000" # Uses: 61055
"chromium.orf" # Uses: 57336
"\377\377\377\366" # Uses: 60207
"5W\002\000\000\000\000\000" # Uses: 59039
"\322\377\377\377" # Uses: 59290
"\000\000\000\000\000\000\000\017" # Uses: 58689
"chro\373ium.org" # Uses: 55926
"\377\377\377(" # Uses: 58874
"\010\000\000\000\000\000\000\000" # Uses: 58216
"\001\000\000\000\000\000\000]" # Uses: 57782
"\007\000\000\000\000\000\000\000" # Uses: 57231
"\377\377\377\377\377\377\377\007" # Uses: 57212
"\377\003" # Uses: 57480
"\001\000\000\000\000\000\000\003" # Uses: 57041
"\211\377\377\377" # Uses: 57167
"\376\377\377\376" # Uses: 57242
"f\000" # Uses: 56338
"9\000" # Uses: 55436
"\377\377\377\377\377\377\377\005" # Uses: 54368
"\026\000\000\000\000\000\000\000" # Uses: 54337
"\001\000\000\000\000\000\000\037" # Uses: 53796
"\377\014" # Uses: 51023
"\005\000" # Uses: 50342
"\000\000\000\000\000\000\000\005" # Uses: 50454
"\000\000\000\013" # Uses: 48783
"\376\377\377\372" # Uses: 48942
"\262\000\000\000\000\000\000\000" # Uses: 47811
"khromium.org" # Uses: 43879
"\016\000\000\000" # Uses: 44774
"\330\377\377\377" # Uses: 44745
"\001\000\000," # Uses: 44067
"\377\377\377\367" # Uses: 40651
"\000\000\000r" # Uses: 33721
"cuom\003orc" # Uses: 33421
"chum\003org" # Uses: 33646
"\323\377\377\377" # Uses: 29006
"B\000" # Uses: 14380
"\006\000\000\000" # Uses: 11307
"\313\377\377\377" # Uses: 10473
"\000\000\000\374" # Uses: 7374
###### End of recommended dictionary. ######
Done 45465347 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.zHzBBD5Iao corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.8cmsOpb81t corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"Veter" # Uses: 1486
"'\000\000\000" # Uses: 1584
"\"\000\000\000" # Uses: 1639
"\001\000\000\000\000\000\000\030" # Uses: 1479
"\016\000\000\000\000\000\000\000" # Uses: 1476
"ConContentTy" # Uses: 1465
"\377\377\377\377\377\377\377\001" # Uses: 1443
"\002\000\000\000" # Uses: 1514
"\227\001\000\000" # Uses: 1425
"monumbe5" # Uses: 1365
"\000\000\000\002" # Uses: 1478
"moxumb" # Uses: 1448
"\007\000\000\000" # Uses: 1499
"ConCont" # Uses: 1404
"mox14" # Uses: 1460
"monum" # Uses: 1464
"\377\377\377\377$\273)\255" # Uses: 1325
"\377\377\377\011" # Uses: 1430
"\000\000\000\033" # Uses: 1428
"mess" # Uses: 1440
"mox29" # Uses: 1314
"BlItenqten" # Uses: 1231
"mox19" # Uses: 1322
"moxjn" # Uses: 1249
"mox13" # Uses: 1291
"gNotAfter" # Uses: 1228
"morol" # Uses: 1241
"\001\000\000\000\000\000\000t" # Uses: 1231
"4\000\000\000\000\000\000\000" # Uses: 1280
"morm" # Uses: 1278
"\364\347~\005\375)\000\000" # Uses: 1148
"moxumbe53" # Uses: 1109
"obe5" # Uses: 1170
"\364\377\377\377" # Uses: 1164
"bool5" # Uses: 1222
"cnull" # Uses: 1127
"moxj" # Uses: 1117
"nbol" # Uses: 1086
"\001\000\000\000\000\000\002\203" # Uses: 1098
"Vnroeis" # Uses: 997
"mox13mor" # Uses: 983
"\377\377\377\377\377\377\377\033" # Uses: 997
"R\013\000\000\000\000\000\000" # Uses: 1011
"mox2" # Uses: 1010
"bT" # Uses: 1045
"Hs|\005\375)\000\000" # Uses: 909
"\001\000\000%" # Uses: 1000
"\000\000\000\000\000\000\000\034" # Uses: 960
"bonl" # Uses: 992
"4\014\000\000\000\000\000\000" # Uses: 843
"\001\000\000\025" # Uses: 890
"\001\000\000\000\000\000\000&" # Uses: 840
"\345\377\377\377" # Uses: 865
"nwmb" # Uses: 765
"\377\377\377\377\377\377\377\034" # Uses: 783
"\001\024" # Uses: 765
"mon*u" # Uses: 733
":\000\000\000" # Uses: 716
"obol" # Uses: 682
"Bl" # Uses: 517
"\367\377\377\377\377\377\377\177" # Uses: 402
"\324\007\000\000\000\000\000\000" # Uses: 316
"\000\000\000\225" # Uses: 306
"\003c\211\014" # Uses: 298
"\376\377\377\362" # Uses: 302
"BlIten" # Uses: 274
"onl" # Uses: 197
"7\000\000\000\000\000\000\000" # Uses: 198
"'\000\000\000\000\000\000\000" # Uses: 180
"des\357\277\275ri" # Uses: 180
"number" # Uses: 161
"monumool" # Uses: 160
"morobe52" # Uses: 100
"[\357\277" # Uses: 112
"mon*" # Uses: 39
"moro" # Uses: 46
"\377\377\377\377\377\377\377\016" # Uses: 30
"\000\000\314\314" # Uses: 19
###### End of recommended dictionary. ######
Done 4933155 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.8cmsOpb81t corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.DCHXfbYF4b corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#1290274	REDUCE cov: 187 ft: 592 corp: 95/24Kb lim: 4096 exec/s: 44492 rss: 42Mb L: 189/1600 MS: 2 CrossOver-EraseBytes-
#1312133	REDUCE cov: 187 ft: 592 corp: 95/24Kb lim: 4096 exec/s: 45245 rss: 42Mb L: 126/1600 MS: 4 ChangeBinInt-ChangeByte-ShuffleBytes-EraseBytes-
#1312943	REDUCE cov: 187 ft: 592 corp: 95/23Kb lim: 4096 exec/s: 45273 rss: 42Mb L: 155/1600 MS: 5 InsertByte-ChangeByte-InsertByte-CrossOver-EraseBytes-
#1313125	REDUCE cov: 187 ft: 592 corp: 95/23Kb lim: 4096 exec/s: 45280 rss: 42Mb L: 114/1600 MS: 2 ChangeBinInt-EraseBytes-
#1313422	REDUCE cov: 187 ft: 592 corp: 95/23Kb lim: 4096 exec/s: 45290 rss: 42Mb L: 104/1600 MS: 2 InsertByte-EraseBytes-
#1319799	REDUCE cov: 187 ft: 592 corp: 95/23Kb lim: 4096 exec/s: 45510 rss: 42Mb L: 98/1600 MS: 2 ChangeByte-EraseBytes-
#1333164	NEW    cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 44438 rss: 42Mb L: 988/1600 MS: 5 InsertByte-ShuffleBytes-CopyPart-ChangeByte-CopyPart-
#1345299	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 44843 rss: 42Mb L: 752/1600 MS: 5 PersAutoDict-InsertByte-ChangeASCIIInt-InsertByte-EraseBytes- DE: "j\000\000\000\000\000\000\000"-
#1352694	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 45089 rss: 42Mb L: 96/1600 MS: 5 ShuffleBytes-ChangeBit-CopyPart-CMP-EraseBytes- DE: "\377\377"-
#1361036	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 45367 rss: 42Mb L: 361/1600 MS: 2 EraseBytes-InsertRepeatedBytes-
#1361043	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 45368 rss: 42Mb L: 681/1600 MS: 2 CopyPart-EraseBytes-
#1361991	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 45399 rss: 42Mb L: 135/1600 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#1373875	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 44318 rss: 42Mb L: 107/1600 MS: 4 ChangeBit-ChangeBit-ChangeASCIIInt-CrossOver-
#1374640	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 44343 rss: 42Mb L: 101/1600 MS: 5 InsertByte-InsertRepeatedBytes-EraseBytes-EraseBytes-InsertRepeatedBytes-
#1406291	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 45364 rss: 42Mb L: 663/1600 MS: 1 EraseBytes-
#1452223	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 45381 rss: 42Mb L: 621/1600 MS: 2 ChangeBinInt-EraseBytes-
#1540433	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 44012 rss: 42Mb L: 610/1600 MS: 5 ChangeBinInt-ChangeASCIIInt-InsertByte-ChangeByte-EraseBytes-
#1681265	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 44243 rss: 42Mb L: 96/1600 MS: 2 ChangeByte-EraseBytes-
#2097152	pulse  cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 43690 rss: 42Mb
#2444943	REDUCE cov: 187 ft: 594 corp: 96/24Kb lim: 4096 exec/s: 43659 rss: 42Mb L: 352/1600 MS: 3 ChangeASCIIInt-ChangeBit-EraseBytes-
#2989063	NEW    cov: 187 ft: 595 corp: 97/25Kb lim: 4096 exec/s: 43956 rss: 42Mb L: 1177/1600 MS: 5 PersAutoDict-CrossOver-CMP-ChangeBit-CMP- DE: "\020\000\000\000\000\000\000\000"-"\036\000\000\000\000\000\000\000"-"\000\000\000\377\377\377\000\017"-
#2994364	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 44034 rss: 42Mb L: 397/1600 MS: 1 CrossOver-
#3010650	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43632 rss: 42Mb L: 332/1600 MS: 1 CrossOver-
#3014967	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43695 rss: 42Mb L: 284/1600 MS: 2 ChangeBinInt-EraseBytes-
#3063581	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43765 rss: 42Mb L: 281/1600 MS: 4 CrossOver-EraseBytes-ChangeBinInt-EraseBytes-
#3078728	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43981 rss: 42Mb L: 241/1600 MS: 2 ChangeByte-EraseBytes-
#3126573	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 44036 rss: 42Mb L: 155/1600 MS: 5 ChangeByte-ChangeBinInt-CMP-PersAutoDict-EraseBytes- DE: "\022W\005\347\032*\000\000"-"\000\000\000\000\000\000\0007"-
#3318126	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43659 rss: 42Mb L: 132/1600 MS: 3 ShuffleBytes-PersAutoDict-EraseBytes- DE: "\000\000\000\377\377\377\000\017"-
#3360811	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43646 rss: 42Mb L: 1249/1600 MS: 5 CopyPart-CrossOver-InsertByte-ChangeByte-EraseBytes-
#3375072	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43832 rss: 42Mb L: 106/1600 MS: 1 EraseBytes-
#3382465	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43928 rss: 42Mb L: 102/1600 MS: 3 InsertByte-CopyPart-EraseBytes-
#3515619	REDUCE cov: 187 ft: 595 corp: 97/24Kb lim: 4096 exec/s: 43945 rss: 42Mb L: 673/1600 MS: 4 ChangeBinInt-InsertRepeatedBytes-EraseBytes-EraseBytes-
#3519539	REDUCE cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 43994 rss: 42Mb L: 571/1600 MS: 5 CopyPart-CrossOver-PersAutoDict-ChangeByte-EraseBytes- DE: "\001\000\000\000"-
#3527962	REDUCE cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 44099 rss: 42Mb L: 556/1600 MS: 3 EraseBytes-ShuffleBytes-InsertRepeatedBytes-
#3532967	REDUCE cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 44162 rss: 42Mb L: 545/1600 MS: 5 EraseBytes-CopyPart-ChangeBinInt-InsertByte-InsertRepeatedBytes-
#3541204	REDUCE cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 43718 rss: 42Mb L: 101/1600 MS: 2 EraseBytes-PersAutoDict- DE: "\007\377\377\377\377\377\377\377"-
#3816204	REDUCE cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 43864 rss: 42Mb L: 544/1600 MS: 5 CMP-ChangeByte-InsertRepeatedBytes-CrossOver-PersAutoDict- DE: "\000\000\000\000\000\000\000\001"-"\036\000\000\000\000\000\000\000"-
#4194304	pulse  cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 44150 rss: 42Mb
#4527092	REDUCE cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 43952 rss: 42Mb L: 100/1600 MS: 3 InsertRepeatedBytes-EraseBytes-CrossOver-
#4710005	REDUCE cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 44018 rss: 42Mb L: 97/1600 MS: 3 EraseBytes-CMP-PersAutoDict- DE: "\001\000\000\000"-"\001\000\000\000\000\000\000\000"-
#5292620	DONE   cov: 187 ft: 595 corp: 97/23Kb lim: 4096 exec/s: 43740 rss: 42Mb
###### Recommended dictionary. ######
"\001\000" # Uses: 14169
"\001\000\000\000\000\000\000\027" # Uses: 14011
"\000\000\000\000\000\000\000\000" # Uses: 13912
"\377\377" # Uses: 14229
"\000\000\000\000" # Uses: 14071
"\000\000\000\010" # Uses: 14041
"\377\377\377\377" # Uses: 14248
"\377\377\377\377\377\377\377\016" # Uses: 14008
"\001\000\000\000\000\000\000\365" # Uses: 13983
"\031\000\000\000\000\000\000\000" # Uses: 14034
"\000\000\000\000\000\000\000\001" # Uses: 13791
"\001\000\000\000" # Uses: 14160
"\001\000\000\000\000\000\000\000" # Uses: 13970
"\327\000\000\000\000\000\000\000" # Uses: 13985
"\006\000\000\000\000\000\000\000" # Uses: 13887
"\027\000\000\000\000\000\000\000" # Uses: 14064
"\001\000\000\033" # Uses: 13928
"\020\000\000\000\000\000\000\000" # Uses: 14087
"\377\377\377\377\377\377\377\377" # Uses: 14071
"\000\000\000\000\000\000\000\030" # Uses: 13868
"\376\377\377\376" # Uses: 13957
"\000\000\000\000\000\000\000\323" # Uses: 14115
"j\000\000\000\000\000\000\000" # Uses: 13776
"\037\000\000\000\000\000\000\000" # Uses: 13899
"\375\377\377\377" # Uses: 13733
"\001\000\000\000\000\000\003\012" # Uses: 13832
"\010\000\000\000\000\000\000\000" # Uses: 13808
"\001\000\000\000\000\000\0001" # Uses: 13641
"\007\377\377\377\377\377\377\377" # Uses: 13862
"\000\000\000\000\000\000\0007" # Uses: 13788
"\033\000" # Uses: 13474
"\001\000\000\000\000\000\000\007" # Uses: 12922
"\000\000\000\000\000\000\000\010" # Uses: 10865
"\036\000\000\000\000\000\000\000" # Uses: 5879
"\000\000\000\377\377\377\000\017" # Uses: 5804
"\022W\005\347\032*\000\000" # Uses: 5488
###### End of recommended dictionary. ######
Done 5292620 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.DCHXfbYF4b corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.7GyDLLQnO9 corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#4631376	REDUCE cov: 435 ft: 691 corp: 125/11940b lim: 4096 exec/s: 53853 rss: 42Mb L: 147/1846 MS: 1 EraseBytes-
#4661443	REDUCE cov: 435 ft: 691 corp: 125/11906b lim: 4096 exec/s: 54202 rss: 42Mb L: 1812/1812 MS: 2 ChangeBinInt-EraseBytes-
#4688964	REDUCE cov: 435 ft: 691 corp: 125/11905b lim: 4096 exec/s: 53896 rss: 42Mb L: 32/1812 MS: 1 EraseBytes-
#4708730	REDUCE cov: 435 ft: 691 corp: 125/11878b lim: 4096 exec/s: 54123 rss: 42Mb L: 876/1812 MS: 1 EraseBytes-
#4722102	REDUCE cov: 435 ft: 691 corp: 125/11877b lim: 4096 exec/s: 53660 rss: 42Mb L: 226/1812 MS: 2 ChangeByte-EraseBytes-
#4808011	REDUCE cov: 435 ft: 691 corp: 125/11868b lim: 4096 exec/s: 54022 rss: 42Mb L: 269/1812 MS: 4 ShuffleBytes-PersAutoDict-ChangeASCIIInt-EraseBytes- DE: "\376\377\377\377"-
#4818967	REDUCE cov: 435 ft: 691 corp: 125/11859b lim: 4096 exec/s: 53544 rss: 42Mb L: 260/1812 MS: 1 EraseBytes-
#4837018	REDUCE cov: 435 ft: 691 corp: 125/11832b lim: 4096 exec/s: 53744 rss: 42Mb L: 1785/1785 MS: 1 EraseBytes-
#4852184	REDUCE cov: 435 ft: 691 corp: 125/11820b lim: 4096 exec/s: 53913 rss: 42Mb L: 349/1785 MS: 1 EraseBytes-
#4963651	REDUCE cov: 435 ft: 691 corp: 125/11810b lim: 4096 exec/s: 53952 rss: 42Mb L: 250/1785 MS: 2 ChangeBit-EraseBytes-
#4972903	REDUCE cov: 435 ft: 691 corp: 125/11809b lim: 4096 exec/s: 53472 rss: 42Mb L: 129/1785 MS: 2 CopyPart-EraseBytes-
#5011199	REDUCE cov: 435 ft: 691 corp: 125/11805b lim: 4096 exec/s: 53883 rss: 42Mb L: 1236/1785 MS: 1 EraseBytes-
#5034198	REDUCE cov: 435 ft: 691 corp: 125/11793b lim: 4096 exec/s: 53555 rss: 42Mb L: 234/1785 MS: 4 CopyPart-ShuffleBytes-ChangeByte-EraseBytes-
#5094616	REDUCE cov: 435 ft: 691 corp: 125/11787b lim: 4096 exec/s: 53627 rss: 42Mb L: 464/1785 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#5134693	REDUCE cov: 435 ft: 691 corp: 125/11786b lim: 4096 exec/s: 53486 rss: 42Mb L: 128/1785 MS: 2 CopyPart-EraseBytes-
#5161991	REDUCE cov: 435 ft: 691 corp: 125/11784b lim: 4096 exec/s: 53770 rss: 42Mb L: 248/1785 MS: 3 ChangeBit-ChangeASCIIInt-EraseBytes-
#5169430	REDUCE cov: 435 ft: 691 corp: 125/11779b lim: 4096 exec/s: 53848 rss: 42Mb L: 249/1785 MS: 4 CrossOver-ChangeASCIIInt-CopyPart-EraseBytes-
#5228608	REDUCE cov: 435 ft: 691 corp: 125/11777b lim: 4096 exec/s: 53353 rss: 42Mb L: 246/1785 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: "\017\000\000\000"-
#5296064	REDUCE cov: 435 ft: 691 corp: 125/11776b lim: 4096 exec/s: 53495 rss: 42Mb L: 10/1785 MS: 1 EraseBytes-
#5320690	REDUCE cov: 435 ft: 691 corp: 125/11769b lim: 4096 exec/s: 53744 rss: 42Mb L: 242/1785 MS: 1 EraseBytes-
#5340641	REDUCE cov: 435 ft: 691 corp: 125/11765b lim: 4096 exec/s: 53406 rss: 42Mb L: 242/1785 MS: 1 EraseBytes-
#5359226	REDUCE cov: 435 ft: 691 corp: 125/11738b lim: 4096 exec/s: 53592 rss: 42Mb L: 1758/1758 MS: 5 InsertByte-EraseBytes-ShuffleBytes-InsertRepeatedBytes-InsertByte-
#5375960	REDUCE cov: 435 ft: 691 corp: 125/11731b lim: 4096 exec/s: 53759 rss: 42Mb L: 227/1758 MS: 4 PersAutoDict-ChangeBit-ChangeBit-EraseBytes- DE: "\377<"-
#5406502	REDUCE cov: 435 ft: 691 corp: 125/11725b lim: 4096 exec/s: 53529 rss: 42Mb L: 236/1758 MS: 2 ChangeBinInt-EraseBytes-
#5417978	REDUCE cov: 435 ft: 691 corp: 125/11717b lim: 4096 exec/s: 53643 rss: 42Mb L: 341/1758 MS: 1 EraseBytes-
#5454069	REDUCE cov: 435 ft: 691 corp: 125/11706b lim: 4096 exec/s: 53471 rss: 42Mb L: 231/1758 MS: 1 EraseBytes-
#5491347	REDUCE cov: 435 ft: 691 corp: 125/11705b lim: 4096 exec/s: 53314 rss: 42Mb L: 46/1758 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#5521898	REDUCE cov: 435 ft: 691 corp: 125/11698b lim: 4096 exec/s: 53610 rss: 42Mb L: 224/1758 MS: 1 EraseBytes-
#5544510	REDUCE cov: 435 ft: 691 corp: 125/11696b lim: 4096 exec/s: 53312 rss: 42Mb L: 222/1758 MS: 2 ChangeByte-EraseBytes-
#5563032	REDUCE cov: 435 ft: 691 corp: 125/11685b lim: 4096 exec/s: 53490 rss: 42Mb L: 180/1758 MS: 2 ChangeBit-EraseBytes-
#5619426	REDUCE cov: 435 ft: 691 corp: 125/11683b lim: 4096 exec/s: 53518 rss: 42Mb L: 192/1758 MS: 4 InsertByte-ChangeBit-CopyPart-EraseBytes-
#5705882	REDUCE cov: 435 ft: 691 corp: 125/11676b lim: 4096 exec/s: 53326 rss: 42Mb L: 215/1758 MS: 1 EraseBytes-
#5707251	REDUCE cov: 435 ft: 691 corp: 125/11621b lim: 4096 exec/s: 53338 rss: 42Mb L: 1703/1703 MS: 4 ChangeByte-ChangeBinInt-EraseBytes-CopyPart-
#5752793	REDUCE cov: 435 ft: 691 corp: 125/11612b lim: 4096 exec/s: 53266 rss: 42Mb L: 206/1703 MS: 2 ChangeASCIIInt-EraseBytes-
#6034894	REDUCE cov: 435 ft: 691 corp: 125/11605b lim: 4096 exec/s: 53406 rss: 42Mb L: 199/1703 MS: 1 EraseBytes-
#6054536	REDUCE cov: 435 ft: 691 corp: 125/11602b lim: 4096 exec/s: 53579 rss: 42Mb L: 74/1703 MS: 2 ChangeByte-EraseBytes-
#6081217	REDUCE cov: 435 ft: 691 corp: 125/11596b lim: 4096 exec/s: 53344 rss: 42Mb L: 193/1703 MS: 1 EraseBytes-
#6141063	REDUCE cov: 435 ft: 691 corp: 125/11595b lim: 4096 exec/s: 53400 rss: 42Mb L: 192/1703 MS: 1 EraseBytes-
#6200630	REDUCE cov: 435 ft: 691 corp: 125/11591b lim: 4096 exec/s: 53453 rss: 42Mb L: 218/1703 MS: 2 ChangeBit-EraseBytes-
#6237763	REDUCE cov: 435 ft: 691 corp: 125/11589b lim: 4096 exec/s: 53314 rss: 42Mb L: 225/1703 MS: 3 CMP-PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\230"-"\371\377\377\377"-
#6308094	REDUCE cov: 435 ft: 691 corp: 125/11582b lim: 4096 exec/s: 53458 rss: 42Mb L: 211/1703 MS: 1 EraseBytes-
#6308486	REDUCE cov: 435 ft: 691 corp: 125/11569b lim: 4096 exec/s: 53461 rss: 42Mb L: 179/1703 MS: 2 ShuffleBytes-EraseBytes-
#6401752	REDUCE cov: 435 ft: 691 corp: 125/11567b lim: 4096 exec/s: 53347 rss: 42Mb L: 177/1703 MS: 1 EraseBytes-
#6409216	REDUCE cov: 435 ft: 692 corp: 126/13978b lim: 4096 exec/s: 53410 rss: 42Mb L: 2411/2411 MS: 4 ShuffleBytes-CopyPart-ChangeBit-CopyPart-
#6422371	DONE   cov: 435 ft: 692 corp: 126/13978b lim: 4096 exec/s: 53077 rss: 42Mb
###### Recommended dictionary. ######
"\376\377\377\377" # Uses: 22849
"\000\000\000\000\000\000\000\000" # Uses: 21193
"\377\377\377\001" # Uses: 22262
"\377\177" # Uses: 23390
"\371\377\377\377" # Uses: 22467
"\377<" # Uses: 23065
"\001\000\000\000" # Uses: 22230
"\02343.4398046510978.3" # Uses: 18228
"\00446." # Uses: 22010
"\000\227" # Uses: 22911
"\001\002" # Uses: 22269
"\372\000" # Uses: 22254
"1907\006\012+\006\001\004\001\202\332K/\001\014)4190264786049.2.8796093" # Uses: 14007
"\000\000\000\020" # Uses: 20033
"\207\006\012+\006\001\004\001\202\332K/\001\014\202\004w814.1250177.17198.68.1261384.814.17198.68.12613" # Uses: 13082
"\001\014\202\002\3719151310031076042312.527488539022276.8133997358391338539.72." # Uses: 12821
"\011\000\000\000\000\000\000\000" # Uses: 18781
"\001\000\000\371" # Uses: 19257
"\376\377\377\377\377\377\377\377" # Uses: 18743
"67.4.4499.45.57.53.53.49.70.54.49.53" # Uses: 13002
"\020\001\000\000" # Uses: 17519
"\000\000" # Uses: 17797
"4194208.81.72057593773686688.81.34359738367.127" # Uses: 11612
"\017\000\000\000" # Uses: 16738
"/\001\014912975.44.72.113554.4.535256004263809.91.72.14540932.1" # Uses: 10932
"558538212615752.527660337714116.555839349003136.527488539022276" # Uses: 9632
"\023\016\000\000\000\000\000\000" # Uses: 14264
"\000\000\000\002" # Uses: 14050
"\001\000\000\012" # Uses: 11994
"\013\000\000\000\000\000\000\000" # Uses: 9465
"\377\377\377\377" # Uses: 5213
"\001\000\000\000\000\000\000\230" # Uses: 497
###### End of recommended dictionary. ######
Done 6422371 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.7GyDLLQnO9 corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.fsJ64wYdSB corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\002" # Uses: 34043
"R\004\006" # Uses: 34135
"\346\235\261\344\272\256" # Uses: 33789
"\033\000\000\000" # Uses: 33775
"VUUUUUU\001" # Uses: 33422
"\005\000\000\000\000\000\000\000" # Uses: 33645
"A\000\000\036" # Uses: 33812
"...&." # Uses: 33582
"\377\030" # Uses: 33779
"\001\006" # Uses: 33549
"U\004\006" # Uses: 33980
".....&." # Uses: 33540
"\000\000\000\224" # Uses: 33885
"\017\000\000@" # Uses: 33465
"\017\000\000 " # Uses: 33182
"\020\000\000\000" # Uses: 33404
"\377\177" # Uses: 33520
"\377\377\377\377\377\000\2040" # Uses: 33212
"\002\000\000\240" # Uses: 33138
"\200\000" # Uses: 32985
"\004\000\000\000\000\000\000\000" # Uses: 32559
"jp" # Uses: 33060
"\014\000\000@" # Uses: 32996
"?s" # Uses: 32784
"\001\000\000\000\000\000\000v" # Uses: 32748
"\346 \000\000\020\235" # Uses: 32540
"\013\000\000\000" # Uses: 32941
"\005\000\000\000" # Uses: 32458
"U\000\010" # Uses: 32796
"\022\000" # Uses: 32425
",0" # Uses: 32786
"\263\000\000\000\000\000\000\000" # Uses: 32145
"uz" # Uses: 32418
"!foo#" # Uses: 32116
"..$." # Uses: 32037
"\001\200" # Uses: 32134
"\021\000\000\000" # Uses: 32340
"\000\000\000\000\000\000\001\253" # Uses: 31886
"@\004\006" # Uses: 31794
"\000\377" # Uses: 31951
"\377\377\377\377\377\377\377\003" # Uses: 32041
"?\000\000\036" # Uses: 31791
" \000\000\021" # Uses: 31642
"\001\000\000\032" # Uses: 31324
"\000\000\000\000\000\000\000\003" # Uses: 30490
"U)\006" # Uses: 30271
"..." # Uses: 30011
"U\006\023" # Uses: 30040
".*.2." # Uses: 28795
"J=" # Uses: 28802
"\377\377\377\377\377\377\377\012" # Uses: 27964
".a........*.F" # Uses: 27333
"\011\000\000\000\000\000\000\000" # Uses: 27291
"\377\377\377\022" # Uses: 26661
"U\204\010" # Uses: 26818
"U\004(" # Uses: 25995
"\346\017 \000 \337" # Uses: 25655
"\201\000\000\010" # Uses: 24590
"U\014\004" # Uses: 23268
"\021\000\000\000\000\000\000\000" # Uses: 22715
"\177\000\000\001" # Uses: 21450
"j=" # Uses: 18399
"U\004\376" # Uses: 17712
"\031\000" # Uses: 17127
"\377\377" # Uses: 15993
"\346\000\000\000\235\000" # Uses: 14588
"\376\376" # Uses: 13305
"\000\000\000\000\000\000\000\002" # Uses: 12430
"\002\000\000\000\000\000\000\000" # Uses: 12230
".......F" # Uses: 11611
"\001\000\000\000\000\000\000\007" # Uses: 10415
"\201\000\000\007" # Uses: 9959
"\241\000\000\005" # Uses: 8029
"\037\000\000\000" # Uses: 7519
"U\006\004" # Uses: 6650
"\007\000\000\200" # Uses: 4190
"\346\235\261\344!\254" # Uses: 3777
"\375\320" # Uses: 294
###### End of recommended dictionary. ######
Done 41580262 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.fsJ64wYdSB corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.9HEADJvFgc corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#26368799	REDUCE cov: 722 ft: 1844 corp: 638/84Kb lim: 4580 exec/s: 296278 rss: 42Mb L: 81/1157 MS: 2 EraseBytes-ChangeBit-
#26701193	REDUCE cov: 722 ft: 1844 corp: 638/84Kb lim: 4580 exec/s: 293419 rss: 42Mb L: 284/1157 MS: 4 EraseBytes-ChangeByte-ShuffleBytes-PersAutoDict- DE: "UUUUUUU\005"-
#26851330	REDUCE cov: 722 ft: 1844 corp: 638/84Kb lim: 4580 exec/s: 295069 rss: 42Mb L: 61/1157 MS: 2 ChangeByte-EraseBytes-
#27184407	NEW    cov: 722 ft: 1845 corp: 639/84Kb lim: 4580 exec/s: 292305 rss: 42Mb L: 411/1157 MS: 2 ChangeBit-CopyPart-
#27383263	NEW    cov: 722 ft: 1846 corp: 640/85Kb lim: 4580 exec/s: 291311 rss: 42Mb L: 648/1157 MS: 1 CopyPart-
#27397314	NEW    cov: 722 ft: 1847 corp: 641/85Kb lim: 4580 exec/s: 291460 rss: 42Mb L: 411/1157 MS: 1 CopyPart-
#27656350	REDUCE cov: 722 ft: 1847 corp: 641/85Kb lim: 4580 exec/s: 291119 rss: 42Mb L: 516/1157 MS: 1 EraseBytes-
#27893947	REDUCE cov: 722 ft: 1847 corp: 641/85Kb lim: 4580 exec/s: 290561 rss: 42Mb L: 47/1157 MS: 2 EraseBytes-ChangeBinInt-
#28013674	NEW    cov: 722 ft: 1849 corp: 642/86Kb lim: 4580 exec/s: 288800 rss: 42Mb L: 1157/1157 MS: 2 CrossOver-CrossOver-
#28022546	NEW    cov: 722 ft: 1850 corp: 643/87Kb lim: 4580 exec/s: 288892 rss: 42Mb L: 364/1157 MS: 2 ChangeByte-CopyPart-
#28198735	REDUCE cov: 722 ft: 1850 corp: 643/87Kb lim: 4580 exec/s: 290708 rss: 42Mb L: 269/1157 MS: 4 EraseBytes-ShuffleBytes-InsertByte-CMP- DE: "\366\000\000\000\000\000\000\000"-
#28787103	REDUCE cov: 722 ft: 1850 corp: 643/87Kb lim: 4580 exec/s: 287871 rss: 42Mb L: 399/1157 MS: 3 EraseBytes-CrossOver-CMP- DE: "x\001\000\000\000\000\000\000"-
#28925250	REDUCE cov: 722 ft: 1850 corp: 643/87Kb lim: 4580 exec/s: 286388 rss: 42Mb L: 73/1157 MS: 2 EraseBytes-PersAutoDict- DE: "2\000\000\000\000\000\000\000"-
#29762448	NEW    cov: 722 ft: 1851 corp: 644/87Kb lim: 4580 exec/s: 286177 rss: 42Mb L: 264/1157 MS: 3 ChangeByte-ChangeBit-PersAutoDict- DE: "\000\000\000\000\000\000\000\000"-
#29836962	REDUCE cov: 722 ft: 1851 corp: 644/87Kb lim: 4580 exec/s: 284161 rss: 42Mb L: 375/1157 MS: 4 EraseBytes-PersAutoDict-InsertRepeatedBytes-ChangeByte- DE: "\377\377\377\377\377\377\001\021"-
#30162393	REDUCE cov: 722 ft: 1851 corp: 644/87Kb lim: 4580 exec/s: 284550 rss: 42Mb L: 262/1157 MS: 1 EraseBytes-
#30818221	REDUCE cov: 722 ft: 1851 corp: 644/87Kb lim: 4580 exec/s: 282735 rss: 42Mb L: 399/1157 MS: 3 CopyPart-EraseBytes-PersAutoDict- DE: "x\001\000\000\000\000\000\000"-
#31372902	NEW    cov: 722 ft: 1852 corp: 645/87Kb lim: 4580 exec/s: 282638 rss: 42Mb L: 204/1157 MS: 1 CopyPart-
#31405587	NEW    cov: 722 ft: 1853 corp: 646/88Kb lim: 4580 exec/s: 280407 rss: 42Mb L: 1157/1157 MS: 5 ShuffleBytes-CopyPart-ChangeBit-ChangeByte-CopyPart-
#32175518	NEW    cov: 722 ft: 1854 corp: 647/89Kb lim: 4580 exec/s: 279787 rss: 42Mb L: 411/1157 MS: 1 CopyPart-
#32896788	REDUCE cov: 722 ft: 1854 corp: 647/89Kb lim: 4580 exec/s: 278786 rss: 42Mb L: 203/1157 MS: 5 ChangeBit-EraseBytes-ChangeByte-ChangeBinInt-InsertByte-
#33194480	NEW    cov: 722 ft: 1855 corp: 648/89Kb lim: 4580 exec/s: 278945 rss: 42Mb L: 411/1157 MS: 2 CrossOver-CopyPart-
#33242021	REDUCE cov: 722 ft: 1855 corp: 648/89Kb lim: 4580 exec/s: 277016 rss: 42Mb L: 264/1157 MS: 1 EraseBytes-
#33455841	DONE   cov: 722 ft: 1855 corp: 648/89Kb lim: 4580 exec/s: 276494 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\004" # Uses: 82552
"\003\000\000\000\000\000\000\000" # Uses: 80278
"\012\000\000\000\000\000\000\000" # Uses: 80247
"\004\000\000\000\000\000\000\000" # Uses: 80346
"WWWW" # Uses: 80274
"\377\377\377\377\377\377\3773" # Uses: 79679
"\001\000\000\000\000\000\000\000" # Uses: 79678
"\314\000\000\000\000\000\000\000" # Uses: 80667
"\011\000\000 " # Uses: 79673
" \000\000\000\000\000\000\000" # Uses: 79368
"OCA\274" # Uses: 79430
"\002\000\000\000\000\000\000\200" # Uses: 78354
";\000\000\000\000\000\000\000" # Uses: 77917
"\260\261\274\272" # Uses: 78586
"\345\345\000\002" # Uses: 77706
"\377\377\377\377\377\377\377\377" # Uses: 77630
"ONCA" # Uses: 77493
"\\CNP" # Uses: 77517
"QNCA" # Uses: 77573
"\037NC\025" # Uses: 77119
"\037\000\000\000\000\000\000\000" # Uses: 77184
"uvvv" # Uses: 76728
"\377\377\377\377\377\377\3778" # Uses: 75530
"\365A\000D" # Uses: 75039
"\000\000\000\000\000\000\000\000" # Uses: 73793
"\004UUUUUUU" # Uses: 71503
"\265\000\000\000\000\000\000\000" # Uses: 71915
"\012\000\000 " # Uses: 70144
"\010\000\000\000\000\000\000\000" # Uses: 70190
"N\305\277~" # Uses: 69833
"CNCA" # Uses: 68853
"UUUUUUU\005" # Uses: 65336
"\001\000\000\000\000\000\000\002" # Uses: 61596
"\376\377\377\377\377\377\377\377" # Uses: 58019
"PNCA" # Uses: 58253
"\204\000\000\000\000\000\000\000" # Uses: 51817
"\005\000\000\000\000\000\000\000" # Uses: 51028
"\001\000\000\000\000\000\000\227" # Uses: 45411
"\000\000\000\000\000\000\000\017" # Uses: 44547
"\377\377\377\377\377\377\001\021" # Uses: 38512
"\211\001\000\000\000\000\000\000" # Uses: 38210
"q\002\000\000\000\000\000\000" # Uses: 37200
"\367?\000\300" # Uses: 28160
"C\003\000\000\000\000\000\000" # Uses: 28127
"n\004\000\000\000\000\000\000" # Uses: 24629
"\001\000" # Uses: 24677
"\000\000\000\000\000\000\000\313" # Uses: 24467
"\253\000\000\000\000\000\000\000" # Uses: 22791
"9vvu" # Uses: 20382
"2\000\000\000\000\000\000\000" # Uses: 17900
"\377\377\377\377\377\377\3779" # Uses: 12974
"\366\000\000\000\000\000\000\000" # Uses: 9284
"x\001\000\000\000\000\000\000" # Uses: 8288
###### End of recommended dictionary. ######
Done 33455841 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.9HEADJvFgc corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.jXJhHtimF1 corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\005" # Uses: 3824
"\003\000\000\000\000\000\000\000" # Uses: 3763
"\001\003" # Uses: 3743
"\001\000\000\000\000\000\000\010" # Uses: 3733
"\024\000\000\000\000\000\000\000" # Uses: 3582
"\000\000\000\000\000\000\000\004" # Uses: 3548
"\017\000\000\000\000\000\000\000" # Uses: 3571
"\000\000\000\000\000\000\000\003" # Uses: 3596
"\001\000\000\000\000\000\000\001" # Uses: 3595
"\000\000\000\000\000\000\000R" # Uses: 3509
"\377\377\377\377\377\377\377\016" # Uses: 3373
"\001\000\000\000\000\000\000\020" # Uses: 3547
"\000\000\000\000\000\000\000\034" # Uses: 3384
"\000\000\000\000\000\000\0005" # Uses: 3533
"\003\000\000\000" # Uses: 3500
"\377\377\377\377\377\377\377\001" # Uses: 3375
"\254\252\252\252\252\252\252*" # Uses: 3432
"@\000\000\000\000\000\000\000" # Uses: 3187
"6\000\000\000\000\000\000\000" # Uses: 3295
"\000\000\000\000\000\000\000\024" # Uses: 3301
"\001\020\000\000\000\000\000\000" # Uses: 3246
"\021\000\000\000\000\000\000\000" # Uses: 3183
"\000\003" # Uses: 3227
"\000\002\000\000\000\000\000\000" # Uses: 3126
"\001\000\000\000\000\000\000@" # Uses: 3185
"\377\377\377\377\377\377\377a" # Uses: 3122
"\022\000\000\000\000\000\000\000" # Uses: 3039
"\377\377\377\377\377\377\377\364" # Uses: 3012
"\001\000\000\003" # Uses: 3168
"VUUUUUUU" # Uses: 3007
"\377\377\377\377\377\377\377\033" # Uses: 2962
"\000\000\000\000\000\000\000\002" # Uses: 2986
"\370\377\377\377\377\377\377\177" # Uses: 3032
"\376\377\377\377\377\377\377\007" # Uses: 2993
"\000\000\000\000\000\000\000\037" # Uses: 2942
"!\000\000\000\000\000\000\000" # Uses: 2920
"\000\001\000\000\000\000\000\000" # Uses: 3021
"\010\000\000\000\000\000\000\000" # Uses: 2950
"\000\000\000\000\000\000\000\007" # Uses: 2880
"\000\000\000\000\000\000\000p" # Uses: 2839
"\377\377\377\377\377\377\377\032" # Uses: 2840
"\377\377\377\377\377\377\377\006" # Uses: 2742
"\001\000\000\000\000\000\004\000" # Uses: 2701
"\001\000\000\000\000\000\000\326" # Uses: 2695
"\377\001\000\000\000\000\000\000" # Uses: 2480
"\000\000\000\000\000\000\000\016" # Uses: 2424
"\261\000\000\000\000\000\000\000" # Uses: 2441
"\001\000\000\000\000\000\000W" # Uses: 2383
"\000\000\000\000\000\000\000S" # Uses: 2309
"\000\000\000\000\000\000\000#" # Uses: 2408
"x\000\000\000\000\000\000\000" # Uses: 2243
"\016\000\000\000\000\000\000\000" # Uses: 2148
"\377?\000\000\000\000\000\000" # Uses: 2126
"\001\001\000\000\000\000\000\000" # Uses: 2016
"\207\000\000\000\000\000\000\000" # Uses: 1976
"W\000\000\000\000\000\000\000" # Uses: 2007
"\311\000\000\000\000\000\000\000" # Uses: 1940
"\377\377\377\377\377\377\001\000" # Uses: 1838
"\000\000\000\000\000\000\0000" # Uses: 1751
"H\003\000\000\000\000\000\000" # Uses: 1650
"\377\377\377\377\377\377\0002" # Uses: 1472
"\001\000\000\000\000\000\000\026" # Uses: 1467
"\000\000\000\000\000\000\000\006" # Uses: 1369
"\225\000\000\000\000\000\000\000" # Uses: 1208
"\270\000\000\000\000\000\000\000" # Uses: 1171
"\312\000\000\000\000\000\000\000" # Uses: 1048
"\200\000\000\000\000\000\000\000" # Uses: 1000
":\000\000\000\000\000\000\000" # Uses: 851
"S\000\000\000\000\000\000\000" # Uses: 922
"\001\000\000\000\000\000\000!" # Uses: 857
"?\000\000\000\000\000\000\000" # Uses: 608
"\001\000\000\000\000\000\000\004" # Uses: 496
"\253\252\252\252\252\252\252*" # Uses: 370
"\377\377\377\377\377\377\377\013" # Uses: 271
"\001\000\000\000\000\000\000\"" # Uses: 168
"\377\377\377\377\377\377\000\000" # Uses: 141
"=\000\000\000\000\000\000\000" # Uses: 42
"\000\000\000\000\000\000\000\025" # Uses: 1
###### End of recommended dictionary. ######
Done 8290939 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.jXJhHtimF1 corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.y0sQQWYQhW corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\002" # Uses: 3182
",\003\000\000\000\000\000\000" # Uses: 3172
"\201\001\000\000\000\000\000\000" # Uses: 3212
"\374\377\377\377" # Uses: 3207
"\000\000\000\000\000\000\002\032" # Uses: 3240
"\001\000\000\011" # Uses: 3176
"+\006\001" # Uses: 3153
"\027\000" # Uses: 3154
"\032est intermediate ca" # Uses: 3078
"0!0\011\006\005+\016\003\002\032\005\000\004\024\341\337\274H\031\342l\317E\002\036\354a\245\037\216\336\251N\344" # Uses: 3104
"\377\006" # Uses: 3078
"\270\002\000\000" # Uses: 3084
"\013\004\003" # Uses: 2958
"\001\000\000\000\000\000\000\003" # Uses: 2964
"\377\377\377\377\377\377\377\013" # Uses: 2916
"\000\000\0073" # Uses: 2905
"\022\001\000\000\000\000\000\000" # Uses: 2922
"\377\003" # Uses: 2921
"\000\000\000\000\000\000\001\\" # Uses: 2829
"\000\014" # Uses: 2996
"\232\000" # Uses: 2888
"\002\225" # Uses: 2909
"\001\000\000\000\000\000\010\220" # Uses: 2854
"\177\004\000\000" # Uses: 2786
"`\005\000\000\000\000\000\000" # Uses: 2698
"\001\000\000\000\000\000\004\266" # Uses: 2704
"h\3730\000\000\000\000\000" # Uses: 2725
"\001\011" # Uses: 2624
"\033\000\000\300" # Uses: 2591
"\010\000\000\000\000\000\000\000" # Uses: 2509
"\000\000\375\360" # Uses: 2421
"\376\377\377\377\377\377\377\377" # Uses: 2489
"\000\001" # Uses: 2429
"\177\007\000\000\000\000\000\000" # Uses: 2423
"\000\000\000\000\000\000\0170" # Uses: 2412
"\224\001" # Uses: 2391
"\000\233" # Uses: 2424
"\377\377\377\024" # Uses: 2215
"\013\000\000\000" # Uses: 2206
"\001\000\000\000\000\000\001%" # Uses: 2223
"U\0352" # Uses: 2111
"\024\000\000\000\000\000\000\000" # Uses: 1900
"\272\001\000\000" # Uses: 1954
"0!0\011\006\005+\016\003\002\032\005\000\004\024\240\275\217\322~H\241\001\311\036\354h\031\353\2627M\364\221\323" # Uses: 1770
"R\231Nr\254\020\233\3348\356 Wy\307\3131\036\350\224\315" # Uses: 1826
"\274\001\000\000\000\000\000\000" # Uses: 1801
"\001\000\000\003" # Uses: 1693
"\001\000\377\376" # Uses: 1557
"\001\000\000\000\000\000\000\011" # Uses: 1418
"\377\377" # Uses: 1132
"E\000\000\000\000\000\000\000" # Uses: 1183
"test i\007#ermediate ca" # Uses: 947
"\001\000\000\000\000\000\0074" # Uses: 996
"U\0355" # Uses: 899
"\001\000\000\000\000\000\000\015" # Uses: 876
"\376\377\377\360" # Uses: 886
"\007\000" # Uses: 750
"\000\000\000\000\000\000\000\012" # Uses: 724
"\377\377\377\376" # Uses: 688
"\000\000\000\000\000\000\000\235" # Uses: 738
"\000\000\000\000\000\000\000\017" # Uses: 644
"\376\377\377\374" # Uses: 661
"\377\377\377\377\377\377\013\371" # Uses: 601
"\000\377" # Uses: 555
"\331\001\000\000\000\000\000\000" # Uses: 519
"\000\013" # Uses: 532
"\000\000\000\006" # Uses: 527
"\000\000\000\000\000!:\"" # Uses: 483
"\243\004\000\000\000\000\000\000" # Uses: 280
"\020\000\000\000" # Uses: 316
"\013\000" # Uses: 320
"\377\377\377\377\377\377\377\"" # Uses: 184
"\377\377\377\377\377\377\377\014" # Uses: 175
"\377\377\377\377\377\377\377\007" # Uses: 106
"\010\001" # Uses: 105
"\000\000\000\003" # Uses: 45
"\017\000\000\000\000\000\000\000" # Uses: 10
"\001\000\002\252" # Uses: 10
###### End of recommended dictionary. ######
Done 10275902 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.y0sQQWYQhW corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.rq4Oigl6B5 corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\004" # Uses: 17160
"\201\000\000\002" # Uses: 17332
"\000\000\000\000\000\000\000:" # Uses: 16795
"\001\000\000\000\000\000\000\004" # Uses: 16704
"\001\000\000\000\000\000\000\006" # Uses: 16820
"\377\377\377\377\377\377\377\003" # Uses: 17171
"\002[" # Uses: 17485
"\001\000\000\000\000\000\000*" # Uses: 16655
",\000\000\000\000\000\000\000" # Uses: 16698
"*\206H\206\367\015\001\011\017" # Uses: 16841
"\001UUUUUUU" # Uses: 16866
"\004\000\000\000\000\000\000\000" # Uses: 16841
"\376\377\377\377" # Uses: 17198
"U\035$" # Uses: 17396
"\001\200" # Uses: 17291
"\000\000\000\000\000\000\000>" # Uses: 16770
"\026\000\000\000\000\000\000\000" # Uses: 16741
"\377\025" # Uses: 17466
"!\000\000\020" # Uses: 17272
"\377\377\377\177" # Uses: 17415
"\022\000\000\000\000\000\000\000" # Uses: 16694
"\001\000\000\000\000\000\002m" # Uses: 16572
"\001\000\000\000\000\000\000T" # Uses: 16665
"\001\000\000\000\000\000\002\011" # Uses: 16772
"\003\265" # Uses: 17475
"+\005\001" # Uses: 17265
"U\035\017" # Uses: 17187
"\201\000\000\000" # Uses: 17380
"\337\000\000o" # Uses: 17093
"+\006\001\004\001\2027\025\012" # Uses: 16469
"\001\000\000\000\000\000\000\007" # Uses: 16663
"\377\377\377\377\377\377\377\007" # Uses: 16644
"%\000\000\000\000\000\000\000" # Uses: 16534
"\241\000\000\000" # Uses: 17312
"U\031\017" # Uses: 17208
"?\004" # Uses: 17389
"\010\000\000\000" # Uses: 17003
"U\035#" # Uses: 16943
"\001\000\000\000" # Uses: 17050
"U\036 " # Uses: 17194
"\000\000\000\000\000\000\000\200" # Uses: 16529
"U\035 " # Uses: 17005
"\001\000\000\000\000\000\000-" # Uses: 16405
"\377\377\377\377\377\377\000\275" # Uses: 16508
"U\035%" # Uses: 16847
"\033\000\000 " # Uses: 16923
".\000\000\000\000\000\000\000" # Uses: 16243
"<\004\000\000" # Uses: 16856
"\011\000\000\000\000\000\000\000" # Uses: 16552
"\000\000\000\000\000\000\0008" # Uses: 16441
"2\000\000\000\000\000\000\000" # Uses: 16223
"\377\000" # Uses: 16806
"U\015%" # Uses: 16752
"+\006\001\004\001\2027\025\007" # Uses: 16008
"\377\377\377\002" # Uses: 16653
"\200\000\000\007" # Uses: 16726
"@\000\000\000\000\000\000\000" # Uses: 16049
"\376\377\377\377\377\377\377\377" # Uses: 16134
"\376\377\377\375" # Uses: 16408
"\377\377\377\377\377\377\377\011" # Uses: 15853
"\001\004" # Uses: 15804
"\000\000\000\000" # Uses: 15640
"\015\000\000@" # Uses: 15623
"\005\000" # Uses: 15374
"j\006\000\000" # Uses: 14599
"\000\000\000\002" # Uses: 14608
"\200\000" # Uses: 14639
"/\000\000\000\000\000\000\000" # Uses: 13945
"\200\000\000\031" # Uses: 13570
"\001\000\000\000\000\000\000\025" # Uses: 12744
"\177\000" # Uses: 13110
"\177\377\377\377\377\377\377\377" # Uses: 12176
"\334\030h.\000\000\000\000" # Uses: 11668
"\026\000\000\000" # Uses: 11598
"U\031\021" # Uses: 9394
"\000\000\000\200" # Uses: 8269
"\013\000" # Uses: 118
"\000\000\000\000\000\000\000)" # Uses: 132
###### End of recommended dictionary. ######
Done 22552165 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.rq4Oigl6B5 corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.uJNJDSSDBh corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 122
```
"\317\375" # Uses: 24016
"\377\377\377\377\377\377\377\377" # Uses: 24033
"`\000\000\000\000\000\000\000" # Uses: 24072
"\004UUUUUUU" # Uses: 23932
"\024\000" # Uses: 24620
"\000\000\000\000\000\000\000\013" # Uses: 23906
"\177\000\000\000" # Uses: 24153
"\000\200" # Uses: 23987
"\377\377\377\377\377\377\377\001" # Uses: 24137
"\377\377\377\023" # Uses: 24528
"\000\014" # Uses: 24064
"\377\377\377\377\377\377\377\004" # Uses: 24079
"\317\375\000\000" # Uses: 24171
"\037\000\000\022" # Uses: 24203
"\001\000\000\000\000\000\000\000" # Uses: 23882
"\377\022" # Uses: 24393
"\377\377\377\377\377\377\377\003" # Uses: 23995
"\015\000\000\000\000\000\000\000" # Uses: 24048
"\001\000\000\000" # Uses: 24182
"\000\000\000\000\000\000\001\277" # Uses: 24003
"\376\377\377\377" # Uses: 24176
"\001\000\000\000\000\000\002j" # Uses: 24075
"\000\000\000\000\000\000\000\252" # Uses: 24212
"U\000\000\000" # Uses: 24314
"\377\377\377\377" # Uses: 23992
"ro" # Uses: 24276
"\200\000" # Uses: 24044
"\375\320" # Uses: 24238
"\177\000" # Uses: 24044
"\200\000\000\000" # Uses: 23944
"\000\000\377\376" # Uses: 24301
"\000\000\000\000\000\000\000\000" # Uses: 24128
"\315\307\307\204\000\000\000\000" # Uses: 23933
"\321\375\000\000" # Uses: 24107
"'\001\000\000\000\000\000\000" # Uses: 23913
"\000\000\000\000" # Uses: 23884
"\321\375" # Uses: 23994
"\223\000\000\000\000\000\000\000" # Uses: 23872
"\253\000\000\000\000\000\000\000" # Uses: 23703
"\377\377\377\377\377\377\377\230" # Uses: 23729
"\027\000\000\000" # Uses: 24012
"\010\000\000\000\000\000\000\000" # Uses: 23995
"\023\000" # Uses: 23974
"V\000\000\000\000\000\000\000" # Uses: 23768
"\003\000\000\200" # Uses: 23675
"\001\000\000\000\000\000\001\314" # Uses: 23906
"\001\000\000\000\000\000\000\003" # Uses: 23649
"!\000\000\025" # Uses: 23775
"\201\000\000\000" # Uses: 23781
"\000\000\000\000\000\000\000\010" # Uses: 23563
"\377Q" # Uses: 23919
"\000\000\000\200" # Uses: 23679
"o\000\000\000" # Uses: 23851
"\001\006" # Uses: 23369
"^\"\011\000\000\000\000\000" # Uses: 23192
"\006UUUUUUU" # Uses: 22891
"\370\000\000\000\000\000\000\000" # Uses: 22941
"\005\000\000\000\000\000\000\000" # Uses: 22741
"I\000" # Uses: 22893
"\001\000\000\000\000\000\000\320" # Uses: 22656
"\021\000\000\000" # Uses: 22559
"3333333\003" # Uses: 21905
"5333333\003" # Uses: 21888
"\032\000\000\000\000\000\000\000" # Uses: 21603
"\020\000\000 " # Uses: 22008
"\377\377\377\377\377\377\377\014" # Uses: 21249
"\001\000\000\000\000\000\002\214" # Uses: 20177
"\016\000\000\000\000\000\000\000" # Uses: 19946
"!\000\000\020" # Uses: 17779
"\242\000" # Uses: 17550
"\377\377\377\006" # Uses: 14310
"\013\000\000\000\000\000\000\000" # Uses: 12193
"\001\000\000\000\000\000\000m" # Uses: 11997
"\001\200" # Uses: 9648
"\315\000\000\000" # Uses: 9183
"\001\023" # Uses: 8089
"\000\217" # Uses: 5831
"\377\377\377\377\377\377\377\034" # Uses: 1798
###### End of recommended dictionary. ######
Done 20051898 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.uJNJDSSDBh corpus/parse_name`
```

