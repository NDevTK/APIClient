# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 4bd23a1a2d80214aed3888425fba0b17ed34c2ff
run: https://github.com/NDevTK/APIClient/actions/runs/50641393851 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 18
```
  Downloaded indexmap v2.14.0
  Downloaded libc v0.2.186
  Downloaded toml_writer v1.1.1+spec-1.1.0
  Downloaded serde v1.0.228
  Downloaded equivalent v1.0.2
  Downloaded utf8parse v0.2.2
  Downloaded fastrand v2.4.1
  Downloaded linux-raw-sys v0.12.1
  Downloaded itoa v1.0.18
  Downloaded clap v4.6.1
  Downloaded thiserror-impl v2.0.18
  Downloaded rustix v1.1.4
  Downloaded tempfile v3.27.0
  Downloaded anstyle v1.0.14
  Downloaded errno v0.3.14
  Downloaded camino v1.2.2
  Downloaded current_platform v0.2.0
  Downloaded anyhow v1.0.102
  Downloaded serde_spanned v1.1.1
  Downloaded getrandom v0.4.2
  Downloaded quote v1.0.45
   Compiling serde_core v1.0.228
   Compiling proc-macro2 v1.0.106
   Compiling quote v1.0.45
   Compiling unicode-ident v1.0.24
   Compiling crossbeam-utils v0.8.21
   Compiling libc v0.2.186
   Compiling zmij v1.0.21
   Compiling utf8parse v0.2.2
   Compiling syn v2.0.117
   Compiling crossbeam-epoch v0.9.18
   Compiling anstyle-parse v1.0.0
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle-query v1.1.5
   Compiling rayon-core v1.13.0
   Compiling colorchoice v1.0.5
   Compiling serde v1.0.228
   Compiling getrandom v0.4.2
   Compiling camino v1.2.2
   Compiling thiserror v2.0.18
   Compiling anstyle v1.0.14
   Compiling serde_json v1.0.150
   Compiling rustix v1.1.4
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling bitflags v2.11.1
   Compiling current_platform v0.2.0
   Compiling linux-raw-sys v0.12.1
   Compiling memchr v2.8.0
   Compiling itoa v1.0.18
   Compiling cfg-if v1.0.4
   Compiling anyhow v1.0.102
   Compiling strsim v0.11.1
   Compiling winnow v1.0.3
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling clap_builder v4.6.0
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling once_cell v1.21.4
   Compiling fastrand v2.4.1
   Compiling rayon v1.12.0
   Compiling tempfile v3.27.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 16.09s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.SYa9fPI3IC corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 191
```
"\006\000" # Uses: 294
"\317\002" # Uses: 309
"\022\000\000\000" # Uses: 293
"\002\000" # Uses: 274
"\377\377\377\377\377\377/0" # Uses: 296
"\002\000\000\000" # Uses: 326
"\015\000\000\000" # Uses: 311
"\377\377\377\377\377\377\377\002" # Uses: 256
"\000\000\000\000\000\000\014\014" # Uses: 256
"\357\000\000\000" # Uses: 285
"\014\000\000\000" # Uses: 303
"\037\006\000\000\000\000\000\000" # Uses: 280
"\377\377\377\377\377\377\377\000" # Uses: 258
"\011\000\000\000" # Uses: 290
"\027\000" # Uses: 260
"\001\000\000\000\000\000\000 " # Uses: 271
"\377\377\377\021" # Uses: 273
"2\000\000\000" # Uses: 242
"E\001\000\000" # Uses: 256
"\001\000\005\033" # Uses: 229
"\000\000\000@" # Uses: 225
"\376\377\377\377\377\377\377\377" # Uses: 222
"\001\000\000\000\000\00000" # Uses: 235
"\000\000\000\000\000\000\000\374" # Uses: 235
"\001\000\000\017" # Uses: 223
"\011\000\000\000\000\000\000\000" # Uses: 205
"\001\000\000\000\000\000\000\010" # Uses: 210
"\032^" # Uses: 190
"\000\000\000\005" # Uses: 199
"\374\377\377\377" # Uses: 225
"\022\000" # Uses: 207
"\377\377" # Uses: 177
"\021\000" # Uses: 184
"\020\377\377\377\377\377\377\377" # Uses: 173
"\000\000\000\000\000\000\000l" # Uses: 199
"\001\000\000@" # Uses: 193
"\001\000\000\001" # Uses: 161
"\007\000\000\000\000\000\000\000" # Uses: 156
"\377\377\377\377\377\377\377\004" # Uses: 193
"\001\000\000\000\000\000\000\004" # Uses: 174
"\377\377\377\377\377\377\377\257" # Uses: 178
"\377\377\377\377\377\377\377\017" # Uses: 179
"\377\377\377\377\377\377\377\034" # Uses: 162
"\003\320" # Uses: 172
"+\000\000\000\000\000\000\000" # Uses: 149
"\377\377\225|" # Uses: 151
"\377\377\377\377\377\377\377\037" # Uses: 163
"\000\004" # Uses: 160
"\000\000\000\000\000\000\000\001" # Uses: 171
"\001\010" # Uses: 143
"\377\377\377?" # Uses: 159
"\377\004" # Uses: 151
"\377\003TU" # Uses: 150
"\377\027" # Uses: 138
"/0\000\000\000\000\000\000" # Uses: 151
"'\000\000\000" # Uses: 141
"A\000\000\000\000\000\000\000" # Uses: 116
"\032\001" # Uses: 110
"\000\000\000\000\000\000\000-" # Uses: 121
"t\001" # Uses: 134
"\000\000\000\000\000\000\000\022" # Uses: 115
"\001\000\000\000\000\000\000\022" # Uses: 125
"\371\377\377\377\377\377\377\377" # Uses: 139
"\001\320" # Uses: 119
"\377\377\377\377\377\377\377\263" # Uses: 93
"\321\002\000\000" # Uses: 103
"\377\377\377\007" # Uses: 109
"\004\000" # Uses: 91
"\001\000\000\004" # Uses: 86
"\005\000" # Uses: 96
"\000\000\000\000\000\000\003\271" # Uses: 68
"\004\000\000\000\000\000\000\000" # Uses: 73
"\007\000" # Uses: 83
"\000\000\000\002" # Uses: 91
"\320\002" # Uses: 68
"\000\000\000\013" # Uses: 35
"\000\000\000\000\000\000\000\005" # Uses: 37
"\000\017" # Uses: 14
###### End of recommended dictionary. ######
Done 541698 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.SYa9fPI3IC corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.IMD13YIDVr corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 121
```
"\025\000\000\000\000\000\000\000" # Uses: 2014
"\200\000\000\000" # Uses: 2060
"]\035#" # Uses: 2039
"\000\024" # Uses: 2035
"\001\002" # Uses: 2066
"!\000\000\020" # Uses: 2012
"\377\377\377\377\377\377\3772" # Uses: 1894
"0\015\006\011*\206HA\367\015\001\001\013\005\000" # Uses: 1973
"<\225\004\000\000\000\000\000" # Uses: 2006
"\006\000" # Uses: 1994
"\000\000\000\000\000\002\213\320" # Uses: 1961
"\001\000\000\000\000\000\002^" # Uses: 2010
"\001\000\000\006" # Uses: 1898
"\021\000\000 " # Uses: 1817
"\000\000\000\001" # Uses: 1815
"\013\000" # Uses: 1836
"(\006\001" # Uses: 1832
"\377\013" # Uses: 1732
"\001\000\000\021" # Uses: 1689
"\003\000" # Uses: 1758
"\004\000\000\000\000\000\000\000" # Uses: 1645
"\001\000\000\000\000\000\000\006" # Uses: 1657
"\000\000\000\357" # Uses: 1632
"\377)" # Uses: 1512
"0\015\006\013*\206H\206\367\015\001\001\013\005\000" # Uses: 1390
"\016\000\000\000\000\000\000\000" # Uses: 1474
"\004\000" # Uses: 1386
"\201\000\000\000" # Uses: 1362
"\001\351" # Uses: 1352
"\032\000\000\000\000\000\000\000" # Uses: 1287
"U\035S" # Uses: 1237
"0\015\006\011*\206\001\015\206\367H\001\013\005\000" # Uses: 1325
"(\000\000\000" # Uses: 1272
"\021\006\000\000\000\000\000\000" # Uses: 1296
"\032\000\000\000" # Uses: 1241
"\012\000\000\000\000\000\000\000" # Uses: 1242
"\014\000\000\000\000\000\000\000" # Uses: 1227
"\377\377\377\377\377\377\001\213" # Uses: 1171
"\377\377\377\376" # Uses: 1119
"\000\000\000\000\000\000\000\001" # Uses: 1144
"\037\000\000\020" # Uses: 1084
"\000\000\000\000\000\000\000\015" # Uses: 1113
"\376\377\377\376" # Uses: 1093
"\001\017" # Uses: 1082
"\000\000\000\377" # Uses: 1035
"\003\000\000\200" # Uses: 1061
"\001\000\000\000" # Uses: 862
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \203R\0347]\323\177\324b\264\333\203\3013\316\036\013\011]U\002\010\240\266me%O\017\2561k" # Uses: 933
"\002\000\000\000\000\000\000\000" # Uses: 876
"\377\377\377)" # Uses: 863
"1\0170\015\006\003U\004\003\014\006ta\206get" # Uses: 829
"\001\021" # Uses: 815
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \237\011m\257\003\364\354\033\346\327\277g\363\354\204\213\240\257\016\356e\362\033\240\"\227\220\345\023fm[" # Uses: 792
"U\205\017" # Uses: 707
"\377\377\377\377\377\377\377?" # Uses: 749
"\000\000\000\023" # Uses: 642
"\001\012" # Uses: 589
"\020\000\000\000\000\000\000\000" # Uses: 610
"\001\010" # Uses: 573
"\377\377\377\375" # Uses: 552
"\002UUUUUUU" # Uses: 525
"\023\001\000\000\000\000\000\000" # Uses: 502
"\001\000\000\000\000\000\0002" # Uses: 447
"\027\000\000\000\000\000\000\000" # Uses: 473
"2\000\000\000\000\000\000\000" # Uses: 453
"\001\000\000\026" # Uses: 455
"\025\000" # Uses: 431
"\377\377\377\377\377\377\377\014" # Uses: 361
"\001\000\000\000\000\000\005>" # Uses: 364
"\377\377\377\024" # Uses: 328
"\377\377\377\377\377\377\377\013" # Uses: 312
"\014\000" # Uses: 273
"\001\000\000\011" # Uses: 297
"\377\002" # Uses: 273
"\377\014" # Uses: 125
"\002\000\000\200" # Uses: 94
"\001\000\000\000\000\000\000\024" # Uses: 19
"\377\377\377\377\377\377\377\003" # Uses: 11
###### End of recommended dictionary. ######
Done 4131895 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.IMD13YIDVr corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.rjAewWSKQt corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#46470984	REDUCE cov: 453 ft: 906 corp: 249/9262b lim: 4096 exec/s: 645430 rss: 42Mb L: 13/133 MS: 4 ChangeByte-EraseBytes-ShuffleBytes-PersAutoDict- DE: "+\003"-
#47418133	REDUCE cov: 453 ft: 906 corp: 249/9261b lim: 4096 exec/s: 640785 rss: 42Mb L: 5/133 MS: 4 EraseBytes-InsertByte-ChangeASCIIInt-ShuffleBytes-
#53029857	REDUCE cov: 453 ft: 906 corp: 249/9260b lim: 4096 exec/s: 646705 rss: 42Mb L: 54/133 MS: 4 CopyPart-ChangeASCIIInt-ShuffleBytes-EraseBytes-
#53838112	REDUCE cov: 453 ft: 906 corp: 249/9259b lim: 4096 exec/s: 640929 rss: 42Mb L: 21/133 MS: 5 ChangeBit-ChangeASCIIInt-InsertByte-PersAutoDict-EraseBytes- DE: "*\007"-
#53923158	REDUCE cov: 453 ft: 906 corp: 249/9256b lim: 4096 exec/s: 641942 rss: 42Mb L: 18/133 MS: 1 EraseBytes-
#54200205	REDUCE cov: 453 ft: 906 corp: 249/9255b lim: 4096 exec/s: 645240 rss: 42Mb L: 55/133 MS: 2 EraseBytes-ChangeASCIIInt-
#54532193	REDUCE cov: 453 ft: 906 corp: 249/9251b lim: 4096 exec/s: 641555 rss: 42Mb L: 51/133 MS: 3 InsertByte-ShuffleBytes-EraseBytes-
#54571643	REDUCE cov: 453 ft: 906 corp: 249/9249b lim: 4096 exec/s: 642019 rss: 42Mb L: 38/133 MS: 5 ShuffleBytes-ChangeBit-PersAutoDict-ChangeBit-EraseBytes- DE: "\377\005"-
#54961725	REDUCE cov: 453 ft: 906 corp: 249/9248b lim: 4096 exec/s: 646608 rss: 42Mb L: 37/133 MS: 2 ChangeBinInt-EraseBytes-
#56717844	REDUCE cov: 453 ft: 906 corp: 249/9247b lim: 4096 exec/s: 644520 rss: 42Mb L: 36/133 MS: 4 ChangeBinInt-ChangeBit-EraseBytes-InsertByte-
#57927664	REDUCE cov: 453 ft: 906 corp: 249/9235b lim: 4096 exec/s: 643640 rss: 42Mb L: 39/133 MS: 5 EraseBytes-PersAutoDict-EraseBytes-ChangeByte-ChangeBit- DE: "\015\000\000\200"-
#58228161	REDUCE cov: 453 ft: 906 corp: 249/9231b lim: 4096 exec/s: 639869 rss: 42Mb L: 35/133 MS: 2 ChangeBinInt-EraseBytes-
#58985635	REDUCE cov: 453 ft: 906 corp: 249/9229b lim: 4096 exec/s: 641148 rss: 42Mb L: 33/133 MS: 4 ChangeByte-ChangeBinInt-ChangeBit-EraseBytes-
#59332911	REDUCE cov: 453 ft: 906 corp: 249/9225b lim: 4096 exec/s: 644922 rss: 42Mb L: 29/133 MS: 1 EraseBytes-
#59754423	NEW    cov: 453 ft: 907 corp: 250/9243b lim: 4096 exec/s: 642520 rss: 42Mb L: 18/133 MS: 2 ChangeBinInt-CopyPart-
#60370024	REDUCE cov: 453 ft: 907 corp: 250/9242b lim: 4096 exec/s: 642234 rss: 42Mb L: 28/133 MS: 1 EraseBytes-
#62708108	REDUCE cov: 453 ft: 907 corp: 250/9241b lim: 4096 exec/s: 646475 rss: 42Mb L: 15/133 MS: 4 InsertByte-ChangeBit-ChangeBit-EraseBytes-
#65147155	NEW    cov: 454 ft: 908 corp: 251/9251b lim: 4096 exec/s: 645021 rss: 42Mb L: 10/133 MS: 2 ChangeBit-CopyPart-
#66624873	REDUCE cov: 454 ft: 908 corp: 251/9249b lim: 4096 exec/s: 640623 rss: 42Mb L: 10/133 MS: 3 EraseBytes-ChangeBinInt-ChangeBinInt-
#67108864	pulse  cov: 454 ft: 908 corp: 251/9249b lim: 4096 exec/s: 645277 rss: 42Mb
#70233967	REDUCE cov: 454 ft: 908 corp: 251/9248b lim: 4096 exec/s: 644348 rss: 42Mb L: 49/133 MS: 4 ChangeBit-CrossOver-ChangeByte-EraseBytes-
#71066005	REDUCE cov: 454 ft: 908 corp: 251/9245b lim: 4096 exec/s: 646054 rss: 42Mb L: 33/133 MS: 3 ChangeASCIIInt-EraseBytes-ChangeBinInt-
#71274569	REDUCE cov: 454 ft: 908 corp: 251/9240b lim: 4096 exec/s: 642113 rss: 42Mb L: 28/133 MS: 4 ChangeByte-CopyPart-ChangeBit-EraseBytes-
#71293681	REDUCE cov: 454 ft: 908 corp: 251/9239b lim: 4096 exec/s: 642285 rss: 42Mb L: 5/133 MS: 2 CrossOver-EraseBytes-
#76347696	REDUCE cov: 454 ft: 908 corp: 251/9235b lim: 4096 exec/s: 641577 rss: 42Mb L: 25/133 MS: 5 ShuffleBytes-CopyPart-PersAutoDict-ChangeByte-EraseBytes- DE: "\200\000\000\001"-
#76385762	REDUCE cov: 454 ft: 908 corp: 251/9230b lim: 4096 exec/s: 641897 rss: 42Mb L: 20/133 MS: 1 EraseBytes-
#76534728	REDUCE cov: 454 ft: 908 corp: 251/9227b lim: 4096 exec/s: 643148 rss: 42Mb L: 17/133 MS: 1 EraseBytes-
#77587948	DONE   cov: 454 ft: 908 corp: 251/9227b lim: 4096 exec/s: 641222 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\0003" # Uses: 138220
"\000\000" # Uses: 150186
"\377\377\377\377\377\377\377\007" # Uses: 138997
"\377\377\377\377\377\377\377\377" # Uses: 138448
"\037\000\000\020" # Uses: 148408
"A\004" # Uses: 149790
"\377\005" # Uses: 149834
"\036\000\000@" # Uses: 149106
"*\003" # Uses: 149799
"\200\000\000\001" # Uses: 147903
"\033\000\000\300" # Uses: 148459
"\015\000\000\000\000\000\000\000" # Uses: 138643
"\300\000\000\177" # Uses: 148098
"\002\000" # Uses: 149056
"\012\000\000\000" # Uses: 148387
"\031\000\000\000\000\000\000\000" # Uses: 138585
"\001\000" # Uses: 149883
"!\000\000\006" # Uses: 148559
"*\004" # Uses: 150343
"\377\377\377\377" # Uses: 147852
"\001\000\000\000\000\000\000\002" # Uses: 138877
"*m" # Uses: 150258
"9\003" # Uses: 149174
"\001\000\000\000\000\000\0004" # Uses: 138334
"\177\000" # Uses: 149868
"\015\000\000\200" # Uses: 149128
"\001\000\000\000\000\000\000\000" # Uses: 137617
"*:" # Uses: 149808
"\377\377\377\377\377\377\3772" # Uses: 138085
"\037\000\000\000" # Uses: 148173
"\377\377\377\377\377\377\377(" # Uses: 137346
"*\007" # Uses: 149345
">\000\000\000\000\000\000\000" # Uses: 137392
"\032\000\000\000\000\000\000\000" # Uses: 137874
"\377\377\377\005" # Uses: 148106
"\177\000\000\000" # Uses: 147581
"\017\000\000\000" # Uses: 147100
"\003\000\000\000" # Uses: 145883
"\030\000" # Uses: 146531
"\377\377\377\377\377\377\377\002" # Uses: 134915
"\004\004" # Uses: 144529
"+\003" # Uses: 139280
"\016\000\000\000\000\000\000\000" # Uses: 127271
"\005\000\000\000" # Uses: 114856
"*^" # Uses: 72765
"\000\035" # Uses: 72475
"\001\031" # Uses: 68299
"*\006" # Uses: 68034
"]\003" # Uses: 65895
###### End of recommended dictionary. ######
Done 77587948 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.rjAewWSKQt corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.yyDZ0eWzS0 corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"\004\000\000\000\000\000\000\000" # Uses: 5408
"U\035$" # Uses: 5434
"\001\000\000\000\000\000\000\007" # Uses: 5290
"U%\037" # Uses: 5313
"\177\000\000\000" # Uses: 5344
"\346\000\000\000\000\000\000\000" # Uses: 5413
"\377\377\377\026" # Uses: 5320
"\000\000\000\036" # Uses: 5262
"\000\000\000\200" # Uses: 5273
"\021\001\000\000" # Uses: 5401
"\377\377\377\357" # Uses: 5222
"\000\237" # Uses: 5101
"\015\000\000@" # Uses: 5142
"\177\000\000\001" # Uses: 4958
"%\000\000\000\000\000\000\000" # Uses: 5009
"W\000\000\000\000\000\000\000" # Uses: 4913
"\011\000\000\000" # Uses: 4853
"U\035\030" # Uses: 4838
"\374\002\000\000\000\000\000\000" # Uses: 4790
"\000\000\000\000\000\000\000e" # Uses: 4649
"\013\004\000\000\000\000\000\000" # Uses: 4670
"\020\000" # Uses: 4689
"\001\000\000\000\000\000\000\004" # Uses: 4546
"\003\252\252\252\252\252\252\252" # Uses: 4536
"\001\000\000\000\000\000\000\013" # Uses: 4534
"\020\000\000 " # Uses: 4577
"\377\377" # Uses: 4621
"\202\000\000\000\000\000\000\000" # Uses: 4668
"1\0350\033\006\003U\004\003\014\024test interme\230iate ca" # Uses: 4580
"\001\036" # Uses: 4553
"!\000\000\020" # Uses: 4552
"U\031\037" # Uses: 4588
"\001\000\000\002" # Uses: 4660
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \002\261\337\254\210\224=\341\214\371\366\025\220\2303\362e\335\003xb.\312\024\030\000\332\236\275\331Y>" # Uses: 4342
"\250\377\377\377" # Uses: 4445
"\023\001\000\000\000\000\000\000" # Uses: 4379
"1\0350\033\006\003U\004\003\014\024test intermedifte ca" # Uses: 4296
"\025\000\000\000\000\000\000\000" # Uses: 4342
"\177\000" # Uses: 4327
"\014\000\000 " # Uses: 4278
"\002\000\000\200" # Uses: 4066
"\000\000\000\000\000\000\000\003" # Uses: 3962
"\000\346" # Uses: 4137
"\000\000\000\000\000\000\001<" # Uses: 3938
"\335\001" # Uses: 3843
"\015\000\000\000\000\000\000\000" # Uses: 3752
"1\0350\033\006\003U\004\003\014\024test intermedi\237\213\232\334ca" # Uses: 3747
"\013\000" # Uses: 3734
"\001\000\000\000\000\000\000\374" # Uses: 3721
"\033\000\000\000\000\000\000\000" # Uses: 3629
"\020\000\000\000\000\000\000\000" # Uses: 3754
"\377\377\377\377\377\377\377\003" # Uses: 3609
"\001\000\000\006" # Uses: 3578
"\000\000\000\000\000\000\000\335" # Uses: 3496
"\017\000\000@" # Uses: 3466
"\377\013" # Uses: 3363
"\201\000\000\000" # Uses: 3432
"\356\377\377\377" # Uses: 3319
"\001\000" # Uses: 3361
"\377\377\377\377\377\002w\013" # Uses: 3226
"\377\377\377\377\377\377\377\222" # Uses: 3155
"\003\000" # Uses: 3159
"\000\000\000\000\000\000\000\231" # Uses: 3152
"\001\000\000\000\000\000\000+" # Uses: 2954
"\376\377\377\376" # Uses: 2822
"\001\000\000\020" # Uses: 2804
"\376\320" # Uses: 2752
"\024\000\000\000\000\000\000\000" # Uses: 2556
"\377\377\377\377\377\377\377\007" # Uses: 2596
"1\0350\033\006\003U\004\003\014\024test in,ermediate ca" # Uses: 2398
"\021\000\000 " # Uses: 2496
"\377\377\377\377\377\377\377)" # Uses: 2297
"\000\000\000\000\000\000\000\022" # Uses: 2071
"\375\320" # Uses: 2022
"\337\001\000\000\000\000\000\000" # Uses: 1818
"\346\000" # Uses: 1805
"\377\377\377\377\377\377\377s" # Uses: 1801
"\000\000\000\027" # Uses: 282
###### End of recommended dictionary. ######
Done 9363320 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.yyDZ0eWzS0 corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.uIJ5QG7vAU corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\377," # Uses: 7012
"\377\377\377\366" # Uses: 7070
"\352\377\377\377" # Uses: 6970
"\000\000\000\200\000\000\000\000" # Uses: 7044
"B++++++" # Uses: 7043
"Luence" # Uses: 7120
"Sequencd" # Uses: 7063
"NumPance" # Uses: 7057
"DletaFrom" # Uses: 7068
"K\270\363[\241\341&\370\335\341\260\304 b^\330m\316a\247\275\332\333\336\251\253\245x\377\023\024^" # Uses: 6742
"\376\377\377\177\000\000\000\000" # Uses: 6960
"\027\000" # Uses: 7005
"Sequenc/e" # Uses: 6830
"\003\000" # Uses: 6955
"\001\000\000\000\000\000\000A" # Uses: 6959
"ContentTy6" # Uses: 6811
"\377\377\377\377\377\377\377G" # Uses: 6820
"\260\374\316x\301fN)5D\301C\343\322h\237r?[nc\027\020~\026=\"\272\200iyJ" # Uses: 6718
"\377\377\377\032" # Uses: 6768
"\024\000\000\000\000\000\000\000" # Uses: 6600
"3\000\000\000\000\000\000\000" # Uses: 6514
"H\000" # Uses: 6443
"Coe;" # Uses: 6332
"\027\000\000\000\000\000\000\000" # Uses: 6330
"\377\377\377\377\377\377\377\343" # Uses: 6275
"\022\000" # Uses: 6322
"\000\000\000\000(z\325\272" # Uses: 6147
"\377\377\377\005" # Uses: 6233
"\377\377\377\377\377\377\377\006" # Uses: 6154
"\205\000\000\000\000\000\000\000" # Uses: 6264
"\021\000\000\000\000\000\000\000" # Uses: 5927
"\210\000\000\000\000\000\000\000" # Uses: 5870
"\001\001" # Uses: 5943
"\001\012" # Uses: 5808
"\035\000\000\000\000\000\000\000" # Uses: 5691
"\377\377\377\377\377\377\377\001" # Uses: 5537
"\014\000\000\000" # Uses: 5441
"\377\377\377\372" # Uses: 5515
"\307=\320\024\313)\000\000" # Uses: 5221
"\000\000\000\004" # Uses: 5261
"\377\377\377\377\377\377\377j" # Uses: 5216
"\376\377\377\376" # Uses: 5161
"\377\011" # Uses: 4974
"\020\000" # Uses: 4920
"\001\000\000\000\000\000\000\023" # Uses: 4947
"\377\377\377\377\377\377\377\010" # Uses: 4747
"\000\000\000\007" # Uses: 4743
"Cequence" # Uses: 4797
"\376\377\377\377" # Uses: 4660
"\351\377\377\377" # Uses: 4572
"1\000\000\000" # Uses: 4723
"\377\377\377\377\377\377\377\375" # Uses: 4709
"DeltaFrom" # Uses: 4654
"\000\000\000\000\000\000\000\264" # Uses: 4648
"\002\000\000\000\000\000\000\000" # Uses: 4613
"\001\002" # Uses: 4714
"\016\000\000\000" # Uses: 4539
"\375\377\377\377" # Uses: 4313
"\001\000\000\007" # Uses: 4286
"\371\261\352\024\313)\000\000" # Uses: 4126
"BlockedQPKI" # Uses: 3979
"VerAPZW1LS" # Uses: 3994
"\352\022p]\347\304\217o\314\342\313\215\274T.\017\303\212\303\216\010\210\015\320J\002\357g\311:\3415" # Uses: 3813
"\010\000\000\000\000\000\000\000" # Uses: 3705
"\251\000\000\000\000\000\000\000" # Uses: 3284
"(Versio" # Uses: 2545
"2\336\013\000" # Uses: 2439
"\013\314\314\313" # Uses: 2487
"m\000" # Uses: 2179
"\001\000\000\016" # Uses: 2014
"\001\000\000\000\000\000\000\016" # Uses: 1653
"\377\377\377\013" # Uses: 1544
"\031\000" # Uses: 1289
"\001\207" # Uses: 1134
"\031\000\000\000" # Uses: 854
"\377\377\377," # Uses: 830
"\377\005" # Uses: 715
"\373\377\377\377" # Uses: 58
###### End of recommended dictionary. ######
Done 20819430 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.uIJ5QG7vAU corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.zM3M2AV8iT corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\0304" # Uses: 3963
"\377\014" # Uses: 3823
"\0270\000\000" # Uses: 3954
"2\000\000\000\000\000\000\000" # Uses: 3815
"\003\000\000\000\000\000\000\000" # Uses: 3735
"\001\012" # Uses: 3761
"\001\000\000\000\000\000\000\010" # Uses: 3690
"((" # Uses: 3766
"\012\000\000\000\000\000\000\000" # Uses: 3766
"\375\377\000\000" # Uses: 3844
"\377\377\374\360" # Uses: 3746
"\001\0004+" # Uses: 3656
"\026\000\000\000\000\000\000\000" # Uses: 3503
"\023\000\000\000" # Uses: 3656
"\023\024\000\000" # Uses: 3550
"\000\200" # Uses: 3500
"\001\000\000\000\000\000\000\003" # Uses: 3411
"\005\000\000\000\000\000\000\000" # Uses: 3417
"02" # Uses: 3340
"\364{" # Uses: 3418
"34\000\000" # Uses: 3417
"\000\000\000\000\000\000\000^" # Uses: 3350
"\301\000\000]" # Uses: 3312
"\377\377\377\377\377\377\377{" # Uses: 3169
"\001\000\000\025" # Uses: 3093
"\377\007" # Uses: 3101
"\030\000\000\000\000\000\000\000" # Uses: 3036
"\000\000\000\000\000\000\000\013" # Uses: 2904
".\000\000\000\000\000\000\000" # Uses: 2941
"3\000\000\000\000\000\000\000" # Uses: 2966
"\377\025" # Uses: 3023
"\020\000" # Uses: 2962
"56" # Uses: 2880
"\376\377" # Uses: 2752
"\377\377/9" # Uses: 2505
"\376\377\377\377\377\377\377\377" # Uses: 2495
"\002Z\000\000" # Uses: 2393
"\377\377\377\377\377\377\377\022" # Uses: 2342
"\377\377\377\030" # Uses: 2408
"\001\000\000\000\000\000\000\020" # Uses: 2292
"\003\001" # Uses: 2331
"\321\375" # Uses: 2378
"\001\000\000\000\000\000\000\005" # Uses: 2310
"\000\000\000%" # Uses: 2240
"\001\000\000\000\000\000\000\002" # Uses: 2045
"\001\000\000\000\000\000\000:" # Uses: 2035
"\031\000\000\000\000\000\000\000" # Uses: 1979
"\004\000\000\000\000\000\000\000" # Uses: 1976
"-B\000\000" # Uses: 1968
"\377\377ST" # Uses: 1983
"\375\377" # Uses: 1891
"\011\000\000\000" # Uses: 1787
"\377\377\377\001" # Uses: 1750
"\001\000\000\000\000\000\000/" # Uses: 1690
"\000\000\000\000\000\000\000\003" # Uses: 1641
"\241\036" # Uses: 1582
"\200\000\000\000" # Uses: 1461
"\001\000\000\000\000\000\002z" # Uses: 1446
"[2" # Uses: 1210
"\001\000\000\000\000\000\0003" # Uses: 1194
"81" # Uses: 1157
"\346\245\000\000" # Uses: 1104
"\377\377\377\377\377\377\003v" # Uses: 1067
"\000\000\000\000\000\000\000 " # Uses: 1090
"\001\000\024)" # Uses: 1035
"\001\000\000\200" # Uses: 1015
"\001\000\000\000\000\000\0001" # Uses: 960
"\374\320" # Uses: 906
"%\000" # Uses: 704
"\000\00003" # Uses: 665
"\000\000\000\000\000\000\000\016" # Uses: 560
"0Z" # Uses: 545
"\002\000\000\000" # Uses: 499
"\377\37734" # Uses: 365
"\000\000\000\200" # Uses: 388
"\377\377\377\377\377\377\377\002" # Uses: 268
"\376\002\000\000" # Uses: 260
"\377\377\377\377\377\377\3772" # Uses: 113
###### End of recommended dictionary. ######
Done 6248952 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.zM3M2AV8iT corpus/der_parser`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.tLhteZgg3u corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#4214998	REDUCE cov: 101 ft: 279 corp: 64/1590b lim: 4096 exec/s: 1404999 rss: 42Mb L: 15/135 MS: 1 EraseBytes-
#4328335	REDUCE cov: 101 ft: 279 corp: 64/1579b lim: 4096 exec/s: 1442778 rss: 42Mb L: 4/135 MS: 2 EraseBytes-EraseBytes-
#4350541	REDUCE cov: 101 ft: 279 corp: 64/1578b lim: 4096 exec/s: 1450180 rss: 42Mb L: 3/135 MS: 1 EraseBytes-
#4361525	REDUCE cov: 101 ft: 279 corp: 64/1577b lim: 4096 exec/s: 1453841 rss: 42Mb L: 2/135 MS: 4 ShuffleBytes-CopyPart-CrossOver-EraseBytes-
#4422596	REDUCE cov: 101 ft: 279 corp: 64/1573b lim: 4096 exec/s: 1474198 rss: 42Mb L: 64/135 MS: 1 EraseBytes-
#4550487	REDUCE cov: 101 ft: 279 corp: 64/1572b lim: 4096 exec/s: 1516829 rss: 42Mb L: 62/135 MS: 1 EraseBytes-
#4726543	REDUCE cov: 101 ft: 279 corp: 64/1571b lim: 4096 exec/s: 1575514 rss: 42Mb L: 63/135 MS: 1 EraseBytes-
#5259340	REDUCE cov: 101 ft: 279 corp: 64/1570b lim: 4096 exec/s: 1314835 rss: 42Mb L: 14/135 MS: 2 EraseBytes-ChangeBinInt-
#5788454	REDUCE cov: 101 ft: 279 corp: 64/1569b lim: 4096 exec/s: 1447113 rss: 42Mb L: 4/135 MS: 4 InsertByte-ChangeBinInt-EraseBytes-ChangeBit-
#6390353	REDUCE cov: 101 ft: 279 corp: 64/1559b lim: 4096 exec/s: 1597588 rss: 42Mb L: 11/135 MS: 4 ChangeBinInt-ChangeBit-ChangeBit-EraseBytes-
#6867454	REDUCE cov: 101 ft: 279 corp: 64/1558b lim: 4096 exec/s: 1373490 rss: 42Mb L: 62/135 MS: 1 EraseBytes-
#6950285	REDUCE cov: 101 ft: 279 corp: 64/1557b lim: 4096 exec/s: 1390057 rss: 42Mb L: 61/135 MS: 1 EraseBytes-
#8388608	pulse  cov: 101 ft: 279 corp: 64/1557b lim: 4096 exec/s: 1398101 rss: 42Mb
#8978807	REDUCE cov: 101 ft: 279 corp: 64/1556b lim: 4096 exec/s: 1282686 rss: 42Mb L: 61/135 MS: 2 CrossOver-EraseBytes-
#11814540	NEW    cov: 101 ft: 280 corp: 65/1657b lim: 4096 exec/s: 1312726 rss: 42Mb L: 101/135 MS: 3 ChangeBit-ChangeByte-CopyPart-
#11929359	REDUCE cov: 101 ft: 280 corp: 65/1647b lim: 4096 exec/s: 1325484 rss: 42Mb L: 5/135 MS: 4 EraseBytes-EraseBytes-ChangeBinInt-EraseBytes-
#12208275	REDUCE cov: 101 ft: 280 corp: 65/1644b lim: 4096 exec/s: 1356475 rss: 42Mb L: 98/135 MS: 1 EraseBytes-
#12237201	REDUCE cov: 101 ft: 282 corp: 66/1742b lim: 4096 exec/s: 1359689 rss: 42Mb L: 98/135 MS: 1 CopyPart-
#12275880	REDUCE cov: 101 ft: 282 corp: 66/1738b lim: 4096 exec/s: 1363986 rss: 42Mb L: 19/135 MS: 4 CopyPart-EraseBytes-ChangeBinInt-EraseBytes-
#12396796	REDUCE cov: 101 ft: 282 corp: 66/1734b lim: 4096 exec/s: 1377421 rss: 42Mb L: 15/135 MS: 1 EraseBytes-
#12442868	REDUCE cov: 101 ft: 282 corp: 66/1733b lim: 4096 exec/s: 1382540 rss: 42Mb L: 14/135 MS: 2 ChangeBinInt-EraseBytes-
#12599919	REDUCE cov: 101 ft: 282 corp: 66/1732b lim: 4096 exec/s: 1399991 rss: 42Mb L: 13/135 MS: 1 EraseBytes-
#16777216	pulse  cov: 101 ft: 282 corp: 66/1732b lim: 4096 exec/s: 1290555 rss: 42Mb
#17303953	NEW    cov: 101 ft: 286 corp: 67/1754b lim: 4096 exec/s: 1331073 rss: 42Mb L: 22/135 MS: 1 CrossOver-
#28774311	REDUCE cov: 101 ft: 286 corp: 67/1746b lim: 4096 exec/s: 1251057 rss: 42Mb L: 37/135 MS: 5 ChangeByte-ChangeBit-ShuffleBytes-ChangeBit-EraseBytes-
#28936338	REDUCE cov: 101 ft: 286 corp: 67/1738b lim: 4096 exec/s: 1258101 rss: 42Mb L: 14/135 MS: 2 EraseBytes-ChangeBinInt-
#33554432	pulse  cov: 101 ft: 286 corp: 67/1738b lim: 4096 exec/s: 1242756 rss: 42Mb
#33968843	REDUCE cov: 101 ft: 286 corp: 67/1732b lim: 4096 exec/s: 1258105 rss: 42Mb L: 15/135 MS: 5 EraseBytes-ChangeBit-EraseBytes-ChangeBit-CrossOver-
#34389705	REDUCE cov: 101 ft: 286 corp: 67/1731b lim: 4096 exec/s: 1273692 rss: 42Mb L: 4/135 MS: 2 ChangeBit-EraseBytes-
#56288975	REDUCE cov: 101 ft: 286 corp: 67/1729b lim: 4096 exec/s: 1250866 rss: 42Mb L: 42/135 MS: 5 CopyPart-EraseBytes-ChangeByte-ChangeBit-ChangeByte-
#56447911	REDUCE cov: 101 ft: 286 corp: 67/1728b lim: 4096 exec/s: 1227128 rss: 42Mb L: 41/135 MS: 1 EraseBytes-
#58736435	REDUCE cov: 101 ft: 286 corp: 67/1727b lim: 4096 exec/s: 1249711 rss: 42Mb L: 12/135 MS: 4 ShuffleBytes-ChangeByte-ChangeByte-EraseBytes-
#58993736	REDUCE cov: 101 ft: 286 corp: 67/1726b lim: 4096 exec/s: 1229036 rss: 42Mb L: 11/135 MS: 1 EraseBytes-
#67108864	pulse  cov: 101 ft: 286 corp: 67/1726b lim: 4096 exec/s: 1242756 rss: 42Mb
#74034212	NEW    cov: 101 ft: 290 corp: 68/1748b lim: 4096 exec/s: 1233903 rss: 42Mb L: 22/135 MS: 1 CopyPart-
#75616812	REDUCE cov: 101 ft: 290 corp: 68/1747b lim: 4096 exec/s: 1219626 rss: 42Mb L: 20/135 MS: 4 ShuffleBytes-ChangeBit-EraseBytes-InsertByte-
#79151207	REDUCE cov: 101 ft: 290 corp: 68/1741b lim: 4096 exec/s: 1236737 rss: 42Mb L: 8/135 MS: 5 CrossOver-EraseBytes-EraseBytes-CopyPart-ShuffleBytes-
#97525897	REDUCE cov: 101 ft: 290 corp: 68/1738b lim: 4096 exec/s: 1219073 rss: 42Mb L: 132/135 MS: 5 EraseBytes-ChangeBit-CopyPart-ChangeBinInt-ChangeBit-
#98280723	REDUCE cov: 101 ft: 290 corp: 68/1737b lim: 4096 exec/s: 1228509 rss: 42Mb L: 131/135 MS: 1 EraseBytes-
#106751203	REDUCE cov: 101 ft: 290 corp: 68/1735b lim: 4096 exec/s: 1227025 rss: 42Mb L: 59/135 MS: 5 ChangeByte-ChangeByte-ShuffleBytes-ChangeBit-EraseBytes-
#124908050	REDUCE cov: 101 ft: 290 corp: 68/1734b lim: 4096 exec/s: 1224588 rss: 42Mb L: 5/135 MS: 2 EraseBytes-ChangeBinInt-
#126027081	REDUCE cov: 101 ft: 290 corp: 68/1733b lim: 4096 exec/s: 1223563 rss: 42Mb L: 4/135 MS: 1 EraseBytes-
#129136078	REDUCE cov: 101 ft: 290 corp: 68/1732b lim: 4096 exec/s: 1218264 rss: 42Mb L: 58/135 MS: 2 ChangeBit-EraseBytes-
#133704587	NEW    cov: 101 ft: 293 corp: 69/1883b lim: 4096 exec/s: 1215496 rss: 42Mb L: 151/151 MS: 4 PersAutoDict-CopyPart-ChangeBit-CopyPart- DE: "\377\377"-
#133718178	REDUCE cov: 101 ft: 293 corp: 69/1879b lim: 4096 exec/s: 1215619 rss: 42Mb L: 147/147 MS: 1 EraseBytes-
#133719986	REDUCE cov: 101 ft: 294 corp: 70/2059b lim: 4096 exec/s: 1215636 rss: 42Mb L: 180/180 MS: 3 CopyPart-CopyPart-CopyPart-
#133750477	REDUCE cov: 101 ft: 294 corp: 70/2035b lim: 4096 exec/s: 1215913 rss: 42Mb L: 156/156 MS: 1 EraseBytes-
#133902348	REDUCE cov: 101 ft: 295 corp: 71/2223b lim: 4096 exec/s: 1217294 rss: 42Mb L: 188/188 MS: 1 CrossOver-
#133996759	NEW    cov: 101 ft: 297 corp: 72/2411b lim: 4096 exec/s: 1218152 rss: 42Mb L: 188/188 MS: 1 CopyPart-
#134016811	REDUCE cov: 101 ft: 297 corp: 72/2389b lim: 4096 exec/s: 1218334 rss: 42Mb L: 166/188 MS: 2 ChangeASCIIInt-EraseBytes-
#134028264	REDUCE cov: 101 ft: 297 corp: 72/2381b lim: 4096 exec/s: 1218438 rss: 42Mb L: 139/188 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#134052445	REDUCE cov: 101 ft: 297 corp: 72/2373b lim: 4096 exec/s: 1218658 rss: 42Mb L: 131/188 MS: 1 EraseBytes-
#134062806	REDUCE cov: 101 ft: 297 corp: 72/2368b lim: 4096 exec/s: 1218752 rss: 42Mb L: 151/188 MS: 1 EraseBytes-
#134204647	REDUCE cov: 101 ft: 297 corp: 72/2357b lim: 4096 exec/s: 1220042 rss: 42Mb L: 140/188 MS: 1 EraseBytes-
#134217244	REDUCE cov: 101 ft: 297 corp: 72/2348b lim: 4096 exec/s: 1220156 rss: 42Mb L: 157/188 MS: 2 CopyPart-EraseBytes-
#134217728	pulse  cov: 101 ft: 297 corp: 72/2348b lim: 4096 exec/s: 1220161 rss: 42Mb
#134239017	REDUCE cov: 101 ft: 297 corp: 72/2339b lim: 4096 exec/s: 1220354 rss: 42Mb L: 179/179 MS: 3 CopyPart-CopyPart-EraseBytes-
#134309738	REDUCE cov: 101 ft: 297 corp: 72/2307b lim: 4096 exec/s: 1220997 rss: 42Mb L: 147/157 MS: 1 EraseBytes-
#134354364	REDUCE cov: 101 ft: 297 corp: 72/2299b lim: 4096 exec/s: 1221403 rss: 42Mb L: 149/149 MS: 1 EraseBytes-
#134565700	REDUCE cov: 101 ft: 297 corp: 72/2285b lim: 4096 exec/s: 1223324 rss: 42Mb L: 135/147 MS: 1 EraseBytes-
#134613041	REDUCE cov: 101 ft: 297 corp: 72/2276b lim: 4096 exec/s: 1223754 rss: 42Mb L: 138/140 MS: 1 EraseBytes-
#134782400	REDUCE cov: 101 ft: 297 corp: 72/2275b lim: 4096 exec/s: 1214255 rss: 42Mb L: 137/140 MS: 4 ChangeBinInt-ChangeByte-InsertByte-EraseBytes-
#134922170	REDUCE cov: 101 ft: 297 corp: 72/2274b lim: 4096 exec/s: 1215515 rss: 42Mb L: 130/140 MS: 5 ChangeBit-InsertRepeatedBytes-CopyPart-EraseBytes-EraseBytes-
#134926112	REDUCE cov: 101 ft: 297 corp: 72/2270b lim: 4096 exec/s: 1215550 rss: 42Mb L: 136/137 MS: 2 ChangeBit-EraseBytes-
#135014848	REDUCE cov: 101 ft: 297 corp: 72/2262b lim: 4096 exec/s: 1216349 rss: 42Mb L: 128/137 MS: 1 EraseBytes-
#135305801	REDUCE cov: 101 ft: 297 corp: 72/2259b lim: 4096 exec/s: 1218971 rss: 42Mb L: 127/137 MS: 3 ChangeBit-CopyPart-EraseBytes-
#135933093	REDUCE cov: 101 ft: 297 corp: 72/2252b lim: 4096 exec/s: 1213688 rss: 42Mb L: 128/137 MS: 2 ChangeBinInt-EraseBytes-
#136930276	REDUCE cov: 101 ft: 297 corp: 72/2244b lim: 4096 exec/s: 1222591 rss: 42Mb L: 129/135 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#137049788	REDUCE cov: 101 ft: 297 corp: 72/2243b lim: 4096 exec/s: 1223658 rss: 42Mb L: 126/135 MS: 2 CopyPart-EraseBytes-
#140945190	REDUCE cov: 101 ft: 297 corp: 72/2241b lim: 4096 exec/s: 1215044 rss: 42Mb L: 126/135 MS: 2 ChangeByte-EraseBytes-
#146841180	DONE   cov: 101 ft: 297 corp: 72/2241b lim: 4096 exec/s: 1213563 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 2331624
"\000\000\000\000\000\000\000\000" # Uses: 2304335
"\377\377" # Uses: 2332173
"\377\377\377\377\377\377\377\007" # Uses: 2282002
",\000\000\000\000\000\000\000" # Uses: 2281292
"\001\000\000\000\000\000\000#" # Uses: 2252185
###### End of recommended dictionary. ######
Done 146841180 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.tLhteZgg3u corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.0LF3V4BSjY corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\376\304" # Uses: 1530
"\002\000" # Uses: 1546
"\\\000\000\000" # Uses: 1595
"\377\377\377\377\377\377\377\037" # Uses: 1484
"\377\377\377\377\377\377\377\256" # Uses: 1486
"\030\000" # Uses: 1552
"N\000\000\000\000\000\000\000" # Uses: 1473
"\376\377\377\377\377\377\377\017" # Uses: 1515
"3\000\000\000" # Uses: 1486
"~\201\203\377" # Uses: 1464
":\000" # Uses: 1509
"\000\000\000\005" # Uses: 1496
"\022\000\000\000" # Uses: 1528
"\002\252\252\252\252\252\252\252" # Uses: 1466
"\377\003" # Uses: 1458
"\000\000\000\000\000\000\000\221" # Uses: 1382
"\001\000\000\000\000\000\000\004" # Uses: 1433
"\001\000\000\000" # Uses: 1408
"\000\001\000\000" # Uses: 1446
"\000\016" # Uses: 1403
"\002\000\000\000\000\000\000\200" # Uses: 1237
"x\377\377\377" # Uses: 1344
"S\000\000\000" # Uses: 1332
"\377Y" # Uses: 1317
"\2479\377\377" # Uses: 1297
"\000\000\000\000\000\000\000\001" # Uses: 1290
"\001\000\000\205" # Uses: 1233
"\220\367\322\036\000\000\000\000" # Uses: 1225
"\010\000\000\000\000\000\000\000" # Uses: 1185
">\002\000\000\000\000\000\000" # Uses: 1210
"\000\000\000\000\000\000\000&" # Uses: 1168
"WUUUUUU\005" # Uses: 1147
"\014\000" # Uses: 1191
"\000\000\000\000\000\000\000\031" # Uses: 1090
"\014\000\000\000\000\000\000\000" # Uses: 1113
"\000\030" # Uses: 1074
"\376\377\370\000" # Uses: 1055
"\024\000\000\000\000\000\000\000" # Uses: 1161
"V\000" # Uses: 1040
"\377\000\000\370" # Uses: 1025
"\001\000\000\000\000\000\000\001" # Uses: 988
"\266\000\000\000" # Uses: 976
"\000\000\000\015" # Uses: 981
"\032\000" # Uses: 908
"\326\001\000\000\000\000\000\000" # Uses: 903
"\233\000\000\000\000\000\000\000" # Uses: 939
"\377\377\377Z" # Uses: 928
"VUUUUUU\005" # Uses: 847
"^\000" # Uses: 854
"\001\000\000\013" # Uses: 851
"\345\000\000\000\000\000\000\000" # Uses: 809
"\001=" # Uses: 822
"T\000" # Uses: 832
"\377\377\203\374" # Uses: 795
"\000\000\000\000\000\000\000(" # Uses: 784
"\025\000\000\000\000\000\000\000" # Uses: 715
"\000\000\000\000\000\000\000\217" # Uses: 669
"\001\012" # Uses: 689
"\000\361" # Uses: 637
"\377\017" # Uses: 578
"\233\000\000\000" # Uses: 616
"5\000\000\000\000\000\000\000" # Uses: 633
"\001\000\020\000" # Uses: 540
"7\000" # Uses: 546
"\377\377\377\002" # Uses: 568
"\377\377\377\377\377\377\000\330" # Uses: 474
"\004UUUUUUU" # Uses: 481
"\001\000\000\012" # Uses: 507
"\377\377\377K" # Uses: 516
"\007\000" # Uses: 483
"\001\000\000\002" # Uses: 475
"\001\013" # Uses: 433
"\000\000\000\000\000\000\000\334" # Uses: 374
"\035\000" # Uses: 392
"\377\377\377\377\377\377\377 " # Uses: 137
"\000\031" # Uses: 107
"\377\377\377\005" # Uses: 111
"\000\000\000\000\000\000\000\330" # Uses: 138
###### End of recommended dictionary. ######
Done 2304625 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.0LF3V4BSjY corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.dkd2fqh6oP corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\012\012\012\012\012\012\032\012\012\012" # Uses: 372
"\005\005\005\365\005" # Uses: 385
"\014\000" # Uses: 345
"\005\005\365\005\005" # Uses: 377
"\001\000\000\000\000\000\0000" # Uses: 344
"\000\020" # Uses: 349
"\013\000\000\000\000\000\000\000" # Uses: 397
"\012\012\012\012\012" # Uses: 309
"\005\005\005\005\365" # Uses: 297
"\002\350\272.\213\242\350\272" # Uses: 356
"\005\005`\005\005" # Uses: 327
"\377\377\377\377\377\377\377\006" # Uses: 309
"\012\012G\012\012\012\012\012\012\012" # Uses: 318
"\012\012\012\012\012\010\012\012\323\012" # Uses: 309
"[\000\000\000\000\000\000\000" # Uses: 322
"\001\000\000\002" # Uses: 312
"\005\0058\005\005" # Uses: 302
"\012\012\364\014\005\000$\014\017\014" # Uses: 277
"\377\377\377\377\377\377\377\217" # Uses: 303
"\012\012\012\012\012\012\012\012\012\012" # Uses: 307
"\000E" # Uses: 292
"\377\005\000\000\000\000\000\000" # Uses: 261
"\012\012\012\012\012\012\014\014\005\000" # Uses: 269
"\000\000\000\000\000\000\000=" # Uses: 244
"\010\012\012\323\012\012\012\012 \377" # Uses: 265
"\001\000\000\000\000\000\000\006" # Uses: 245
"\020\000" # Uses: 291
"\001\000\000\000\000\000\001\030" # Uses: 243
"\001\000\000\000\000\000\000\002" # Uses: 230
"I\000" # Uses: 237
"\005\005\012\012\012" # Uses: 257
"*************************\022" # Uses: 216
"Y\000\000\000\000\000\000\000" # Uses: 242
"\012\012\012\012\012\012\012\032\012\012" # Uses: 181
"K\000\000\000\000\000\000\000" # Uses: 217
"\377\377\377\003" # Uses: 234
"\377\377\377\377\377\377\377O" # Uses: 207
"\000\012" # Uses: 226
"\377X" # Uses: 226
"\000\000\000\000\000\000\000\012" # Uses: 202
"\377\377\377\377\377\377\377\030" # Uses: 207
"L\000\000\000" # Uses: 223
"\254\252\252\252\252\252\252\002" # Uses: 216
"O\000\000\000\000\000\000\000" # Uses: 227
"\020\340" # Uses: 219
"\001\000\000\005" # Uses: 188
"'\000\000\000" # Uses: 218
"\012\012\013\013\013\013\013\013\013\013" # Uses: 190
"\001\000\000\000\000\000\000\004" # Uses: 194
"\002\000" # Uses: 186
"~\000\000\000" # Uses: 162
"\000\000\000\000\000\000\000g" # Uses: 167
"\377\377\377\377\377\377\377\017" # Uses: 178
"UUUUUUU\005" # Uses: 173
"\003\000\000\000\000\000\000\000" # Uses: 159
"\012\012\000\000\000\000\000\022 \377" # Uses: 161
"\012\012\010\012\012\323\012\012\012\012" # Uses: 144
"\012\012\012\012\012\012\012\012\022 " # Uses: 146
"\000\000\000\000\000\000\000\027" # Uses: 123
"accept" # Uses: 90
"\012\012\012\012\012\012\012\323**" # Uses: 106
"\037\000\000\000\000" # Uses: 96
"\005\005\373\372\372" # Uses: 98
"\006\006\006\006\006\001" # Uses: 107
"\001\000\000I" # Uses: 99
"\377\377\377X" # Uses: 102
"\001\000\000\006" # Uses: 91
"\012\012\012\012\012\012\012\032\012\370" # Uses: 82
"\377?" # Uses: 75
"\000\000\377 " # Uses: 73
"\005\005\005\005\010" # Uses: 67
"\000\000\000\000\000\000\000\034" # Uses: 71
"\000\000\000\000\000\000\000." # Uses: 33
"\012\012\000\000\000\000\000\000\005\021" # Uses: 34
"\005!\005\005\005" # Uses: 36
"\200\000" # Uses: 38
"\377\377\377\377\377\377\377?" # Uses: 14
"\031\000" # Uses: 1
###### End of recommended dictionary. ######
Done 1693029 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.dkd2fqh6oP corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.OeeIIeaDNO corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\005" # Uses: 1125
"\376\000\000\000" # Uses: 1110
"\003\313" # Uses: 1066
"\000\000\000\011" # Uses: 1152
"\004\000" # Uses: 1054
"\000\000\000\027" # Uses: 1146
"\320\000\000\000\000\000\000\000" # Uses: 1092
"\020\000\000\000\000\000\000\000" # Uses: 1051
"x\000\000\000\000\000\000\000" # Uses: 1131
"\001\000H\241" # Uses: 1040
"\376\377V\000" # Uses: 1086
"\001\000\000\000\000\000\012\000" # Uses: 1087
"\377\016\001\346" # Uses: 1002
"\377\377\377\377\377\377\377\003" # Uses: 1032
"\370\001\000\000\000\000\000\000" # Uses: 959
"\001\000\000\000\000\000\001{" # Uses: 973
"\006*" # Uses: 934
"\377\377\377\377" # Uses: 992
"v\376" # Uses: 948
"\001\000\000\026" # Uses: 878
"@\001\000\000\000\000\000\000" # Uses: 919
"\377\377\377\377\377\001\223\025" # Uses: 936
"\001\000\000\000\000\000\000\004" # Uses: 930
"=\001\000\000\000\000\000\000" # Uses: 904
"\000\000\001\214" # Uses: 910
"\001\011\377\376" # Uses: 897
"\0003;\241" # Uses: 907
"|\000\000\000\000\000\000\000" # Uses: 974
"\015\000\000\000\000\000\000\000" # Uses: 860
"\001\000\000\000\000\000\000\024" # Uses: 850
"\001\003\377\"" # Uses: 859
"\014\003\000\000\000\000\000\000" # Uses: 874
"\033\005\010\000" # Uses: 849
"\001\000\377l" # Uses: 828
"\322\000\000\000\000\000\000\000" # Uses: 802
"\377\355\356>" # Uses: 779
"&\000\000\000\000\000\000\000" # Uses: 778
"\370\002" # Uses: 802
"\342rb\000" # Uses: 764
"\377\020" # Uses: 764
"\000\000\000\000\000\000\001\222" # Uses: 729
"\024&&\000" # Uses: 681
"\025\000\000\000" # Uses: 727
"Y\377\000\000" # Uses: 708
"\001\002" # Uses: 673
"\035\000\000\000" # Uses: 639
"\031\000\000\000\000\000\000\000" # Uses: 699
"\000\000" # Uses: 617
"\003\000\000\000" # Uses: 646
"\364\000\000\000\000\000\000\000" # Uses: 588
"\000\000\000\000\000\000\000\273" # Uses: 611
"\001\035\035\024" # Uses: 546
"6\000\000\000\000\000\000\000" # Uses: 548
"\001\000\000\000\000\000\000\365" # Uses: 580
"a\000\000\000\000\000\000\000" # Uses: 544
"\244jc\000" # Uses: 483
"\001\274" # Uses: 443
"\364\377\001\000" # Uses: 467
"Q\000\000\000\000\000\000\000" # Uses: 427
"\001\000l^" # Uses: 435
"\377\376\374I" # Uses: 384
"\003+\000\000\000\000\000\000" # Uses: 388
")\001\000\000\000\000\000\000" # Uses: 355
"H\000\000\000\000\000\000\000" # Uses: 347
"\222\370\377\000" # Uses: 375
"\001\005\011k" # Uses: 363
"\327\007\000\000\000\000\000\000" # Uses: 320
"\314\001\000\000\000\000\000\000" # Uses: 264
"\000\377\370\241" # Uses: 271
"\251*\000\000" # Uses: 267
"\000\003\002\223" # Uses: 235
"\000\000\000\000\000\000\000\332" # Uses: 200
"\010{" # Uses: 215
"\3273" # Uses: 189
"\254\000" # Uses: 201
"\377\377\377\377\377\377\0041" # Uses: 209
"\305\377,\000" # Uses: 178
"l\000\006\000" # Uses: 58
###### End of recommended dictionary. ######
Done 1975262 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.OeeIIeaDNO corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.xshYOeEvBH corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"I\222$I\222$I\002" # Uses: 484
"v\000\000\000\000\000\000\000" # Uses: 476
"Q\000\000\000\000\000\000\000" # Uses: 481
"\000\003" # Uses: 454
"\377\377\377\377\377\377\377s" # Uses: 469
"\314\000\000\000\000\000\000\000" # Uses: 452
"[4\000\000" # Uses: 488
"\260\000\000\000\000\000\000\000" # Uses: 489
"\3220\000\000" # Uses: 472
"\253\252\252\252\252\252\252\012" # Uses: 446
"\005\364" # Uses: 489
"\377\377\377\010" # Uses: 435
"\001\000\000^" # Uses: 380
"VUUUUUU\005" # Uses: 419
"\000\000\002&" # Uses: 423
"\016\000\000\000\000\000\000\000" # Uses: 416
"\000\000\000\020" # Uses: 379
"\006\005" # Uses: 396
"Z\004" # Uses: 354
"e\000\000\000\000\000\000\000" # Uses: 397
"1\000\000\000\000\000\000\000" # Uses: 357
"\014\000\000\000\000\000\000\000" # Uses: 354
"\372\001\000\000\000\000\000\000" # Uses: 352
"\377\021" # Uses: 387
"\012\252\252\252\252\252\252\252" # Uses: 337
"\000\000\000\003" # Uses: 350
"U\000\000\000\000\000\000\000" # Uses: 373
"\016\235" # Uses: 361
"E)" # Uses: 319
"\006\005\000\000" # Uses: 335
"7\000\000\000\000\000\000\000" # Uses: 310
"\026\002\000\000\000\000\000\000" # Uses: 335
"/6\000\000" # Uses: 367
"E\002\000\000" # Uses: 339
"\377\377\012\302" # Uses: 355
"y\014" # Uses: 345
"\376\003\000\000" # Uses: 294
"\377\377\377\005" # Uses: 319
"#\000\000\000\000\000\000\000" # Uses: 338
"\0101" # Uses: 292
"\000\000\000\000" # Uses: 305
"\326\014\000\000" # Uses: 285
"K\000\000\000" # Uses: 269
"\027\000" # Uses: 260
"\000\000\000\000\000\000\003X" # Uses: 277
"\001\000\000\000\000\000\000$" # Uses: 265
"\3751\000\000" # Uses: 277
"\001," # Uses: 253
"$\000\000\000\000\000\000\000" # Uses: 257
"5\000" # Uses: 276
"3\016" # Uses: 249
"\004\000\000\000" # Uses: 248
"\377\377\000N" # Uses: 227
"UnknownFramePayload 5" # Uses: 222
"\377\377\377\377\377\377\003\215" # Uses: 223
"\000\000\000\000\000\000\000\014" # Uses: 225
"s1" # Uses: 198
"\211\000" # Uses: 201
"\001K" # Uses: 181
"\377\377\377\007" # Uses: 216
"\377\377\377\377\377\377\377\024" # Uses: 189
"\000\000\000\000\000\000\0014" # Uses: 184
"L,\000\000" # Uses: 185
"=\360" # Uses: 181
")\002\000\000\000\000\000\000" # Uses: 181
"\000\000\000\000\000\000\000\024" # Uses: 184
"\377\377\377\377\377\377\377," # Uses: 130
"\377\033" # Uses: 119
"\320\000\000\000" # Uses: 105
"B\000\000\000\000\000\000\000" # Uses: 105
"\001\025" # Uses: 98
"\000\001F\010" # Uses: 100
"\376\377\377\377\377\377\377\377" # Uses: 66
"\360\003\000\000\000\000\000\000" # Uses: 18
"\241\000\000\000\000\000\000\000" # Uses: 8
"\377\377\377\026" # Uses: 14
"\0103" # Uses: 9
"\000\000\000\000\000\000\000\025" # Uses: 0
###### End of recommended dictionary. ######
Done 3065836 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.xshYOeEvBH corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.rVU4AB6uEO corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#14249223	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137011 rss: 42Mb L: 123/2841 MS: 1 EraseBytes-
#14356067	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136724 rss: 42Mb L: 642/2841 MS: 4 ChangeBit-ShuffleBytes-ChangeBinInt-EraseBytes-
#14365591	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136815 rss: 42Mb L: 66/2841 MS: 4 EraseBytes-InsertByte-ChangeBinInt-InsertByte-
#14417075	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137305 rss: 42Mb L: 40/2841 MS: 4 ChangeBit-EraseBytes-ChangeByte-CrossOver-
#14426441	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136098 rss: 42Mb L: 135/2841 MS: 1 EraseBytes-
#14594387	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136396 rss: 42Mb L: 29/2841 MS: 1 EraseBytes-
#14688204	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137272 rss: 42Mb L: 39/2841 MS: 2 ChangeByte-EraseBytes-
#14711447	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136217 rss: 42Mb L: 830/2841 MS: 3 ChangeBinInt-ChangeASCIIInt-EraseBytes-
#14722788	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136322 rss: 42Mb L: 156/2841 MS: 1 EraseBytes-
#14840079	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137408 rss: 42Mb L: 124/2841 MS: 1 EraseBytes-
#14873967	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136458 rss: 42Mb L: 63/2841 MS: 3 EraseBytes-ChangeByte-CrossOver-
#14952976	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137183 rss: 42Mb L: 860/2841 MS: 4 PersAutoDict-ChangeBinInt-ShuffleBytes-EraseBytes- DE: "\377\377\377\377\377\377\377\037"-
#14960047	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137248 rss: 42Mb L: 824/2841 MS: 1 EraseBytes-
#15018583	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136532 rss: 42Mb L: 812/2841 MS: 1 EraseBytes-
#15059145	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136901 rss: 42Mb L: 259/2841 MS: 2 EraseBytes-CrossOver-
#15065666	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136960 rss: 42Mb L: 257/2841 MS: 1 EraseBytes-
#15242812	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137322 rss: 42Mb L: 28/2841 MS: 1 EraseBytes-
#15270875	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136347 rss: 42Mb L: 5/2841 MS: 3 EraseBytes-ShuffleBytes-ChangeASCIIInt-
#15276046	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136393 rss: 42Mb L: 263/2841 MS: 1 EraseBytes-
#15335187	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136921 rss: 42Mb L: 144/2841 MS: 1 EraseBytes-
#15369263	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137225 rss: 42Mb L: 186/2841 MS: 1 EraseBytes-
#15374059	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137268 rss: 42Mb L: 120/2841 MS: 1 EraseBytes-
#15475000	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136946 rss: 42Mb L: 256/2841 MS: 1 EraseBytes-
#15630378	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137108 rss: 42Mb L: 32/2841 MS: 3 ShuffleBytes-ChangeASCIIInt-EraseBytes-
#15892849	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137007 rss: 42Mb L: 40/2841 MS: 1 EraseBytes-
#15947890	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137481 rss: 42Mb L: 93/2841 MS: 1 EraseBytes-
#15998723	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136741 rss: 42Mb L: 859/2841 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#16168820	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137023 rss: 42Mb L: 62/2841 MS: 2 ShuffleBytes-EraseBytes-
#16215081	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137415 rss: 42Mb L: 39/2841 MS: 1 EraseBytes-
#16308814	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137048 rss: 42Mb L: 37/2841 MS: 3 ShuffleBytes-EraseBytes-CrossOver-
#16324890	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137183 rss: 42Mb L: 123/2841 MS: 1 EraseBytes-
#16327496	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137205 rss: 42Mb L: 114/2841 MS: 1 EraseBytes-
#16361068	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137487 rss: 42Mb L: 811/2841 MS: 2 ChangeByte-EraseBytes-
#16391689	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 137745 rss: 42Mb L: 30/2841 MS: 1 EraseBytes-
#16433625	REDUCE cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136946 rss: 42Mb L: 808/2841 MS: 1 EraseBytes-
#16541710	DONE   cov: 134 ft: 579 corp: 155/17Kb lim: 4096 exec/s: 136708 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000" # Uses: 37704
"\001\000\000\000\000\000\000\000" # Uses: 36509
"\000\035" # Uses: 38071
"\000\000\000\004" # Uses: 37839
"\000\000\000\000\000\000\000\004" # Uses: 36139
"\004\000" # Uses: 38049
"\001\033" # Uses: 38268
"\001\000\000\000\000\000\334\021" # Uses: 36504
"\015\000\000\000" # Uses: 37740
"\001\000" # Uses: 38208
"\012\000\000\000\000\000\000\000" # Uses: 36468
"\001\000\000\000\000\000\0001" # Uses: 36513
"\022\000" # Uses: 38129
"\377\377\377\377\377\377\377\377" # Uses: 36165
"\376\377\376\277" # Uses: 37266
"\013\000" # Uses: 37804
"\001\000\000]" # Uses: 37162
"\000\000\000\000\000\000\000\002" # Uses: 36187
"\030\000\000\000" # Uses: 37349
"\032\000" # Uses: 38010
"\316\000\000\000" # Uses: 36873
"\001\000\000\000\000\000\001\301" # Uses: 35411
"\377\377\377\377\377\377\377\037" # Uses: 35761
"\377\377\377\377" # Uses: 36938
"\000\000\000\000\000\000\000\226" # Uses: 35273
"\343\000" # Uses: 36963
"\003\000\000\000\000\000\000\000" # Uses: 35484
"\021r\000\000\000\000\000\000" # Uses: 34918
"]\002\000\000" # Uses: 35925
"\033\000\000\000" # Uses: 35581
"6\000" # Uses: 35355
"\000\000\000\007" # Uses: 34857
"\003\000" # Uses: 35428
"\004\000\000\000\000\000\000\000" # Uses: 32025
"0\000" # Uses: 33795
"\377\377\377\377\377\377\377\030" # Uses: 31434
"\377\377\377\377\377\377\377\007" # Uses: 31564
"\377\377\377\374" # Uses: 29110
"\377\377\377\307" # Uses: 26334
"1\000\000\000" # Uses: 25331
"\377\377\377\377\377\377\377\002" # Uses: 23515
###### End of recommended dictionary. ######
Done 16541710 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.rVU4AB6uEO corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.wuc2Y8Hax0 corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"oh" # Uses: 426
"unon+" # Uses: 426
"con-length" # Uses: 435
"proxy-a" # Uses: 438
"\200\000\000\000" # Uses: 407
"\012\000\000\000" # Uses: 406
"\214\377\377\377" # Uses: 398
"contut" # Uses: 414
"unou" # Uses: 415
"content-l" # Uses: 383
"content-leng|h" # Uses: 377
"content-legt" # Uses: 373
"\000\000\000\000\000\000\000\034" # Uses: 398
"transfer-" # Uses: 368
"\001\223" # Uses: 397
"un" # Uses: 362
"\377\377\377\020" # Uses: 391
"da" # Uses: 351
"gony-authenticlengength" # Uses: 360
"ncon" # Uses: 325
"trzlsfer-encoding" # Uses: 347
"\001\000\000\004" # Uses: 344
"\376\377\377\372" # Uses: 329
"\377\377\377\377\377\377\377`" # Uses: 355
"\367\377\377\377\377\377\377\177" # Uses: 356
"tps" # Uses: 304
"\377\377\377\033" # Uses: 330
"\010\000\000\000\000\000\000\000" # Uses: 268
"sec0" # Uses: 292
"nc" # Uses: 263
"lt\357O" # Uses: 288
"dnoatio" # Uses: 282
"`nsfer-encoding" # Uses: 282
"transfer-enconten" # Uses: 274
"\000\000\000\001" # Uses: 245
"proxy-authenate" # Uses: 259
"2\001" # Uses: 225
"proqy-authenticate" # Uses: 206
"nn" # Uses: 263
"0dn" # Uses: 220
"non" # Uses: 176
"\002\000\000\000\000\000\000\000" # Uses: 205
"\377\377\377\377\377\377\377\011" # Uses: 172
"sec0dnon" # Uses: 171
"\011\000" # Uses: 204
"oectn" # Uses: 159
"\012\000" # Uses: 160
"\212\314b&" # Uses: 176
"\306\000\000\000\000\000\000\000" # Uses: 164
"S\000\000\000\000\000\000\000" # Uses: 165
"\001\000\000\000\000\000\000\013" # Uses: 150
"gony-authefticlength" # Uses: 163
"\377\007" # Uses: 149
"dnpo" # Uses: 141
"\001\000\000\035" # Uses: 138
"content-leng|j" # Uses: 127
"\272%\217\014" # Uses: 144
"gonticleng" # Uses: 107
"proxy-au" # Uses: 124
"ohfdnon" # Uses: 114
"s'" # Uses: 101
"uno" # Uses: 99
"#o" # Uses: 88
"ouket-c" # Uses: 80
"kie" # Uses: 60
"\377\377\377\377\377\377\377K" # Uses: 74
"no" # Uses: 78
"oco" # Uses: 68
"\202\377\377\377" # Uses: 61
"secou" # Uses: 69
"\002\000\000\000" # Uses: 50
")\000\000\000\000\000\000\000" # Uses: 45
"proxy+authenticaenti" # Uses: 51
"\021\000\000\000" # Uses: 37
"\245\002\000\000\000\000\000\000" # Uses: 38
"d222" # Uses: 34
"proxy-authen" # Uses: 19
"\377\377\377q" # Uses: 23
###### End of recommended dictionary. ######
Done 1598246 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.wuc2Y8Hax0 corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.AaR6ZCZyWO corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 122
```
"http://fobPr/y?ao=\344\366\374" # Uses: 1690
"\006\000\000\000\000\000\000\000" # Uses: 1743
"\010\003\000\000\000\000\000\000" # Uses: 1742
"\377\377\377\177\031t `\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\367\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377" # Uses: 1482
"http://coo!/bqr?y=\344\366\374" # Uses: 1692
"\000\000\000\000\000\000\000\012" # Uses: 1712
"\001\000\000\006" # Uses: 1718
"\377\377\377\177ot!`\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377" # Uses: 1468
"http://foo!/bqr?y=\344\366\374" # Uses: 1662
"\001\015\353\331" # Uses: 1645
"\364\000\000\000\000\000\000\000" # Uses: 1583
"ht\364p://foo!/bar?y=\344\366\374" # Uses: 1527
"f\177\363m" # Uses: 1665
"\001\000\001/" # Uses: 1641
"http:\257/fo\377\377\377\377\377\377\377\377Q'\035\374" # Uses: 1468
"z\217\213\000" # Uses: 1596
"\377\377\377\005" # Uses: 1612
"\0014" # Uses: 1477
"http://foo!/bar?yD\344\366\374" # Uses: 1446
"x.\214/" # Uses: 1482
"http://foo!/barOJa6\366\374" # Uses: 1340
"\001\252\252\252\252\252\252\252" # Uses: 1368
"ht/0.1$M\263ved" # Uses: 1401
"\377\377\377\377\377\377\377\027" # Uses: 1360
"http://foo!/bar7y=\344\366\374" # Uses: 1330
"\001\221" # Uses: 1371
"\377\377\377\377\377\377\001\211" # Uses: 1334
"http\307\320\320\231\220\220\336\320bar?y=\344\366\374" # Uses: 1267
"qqngth: 0" # Uses: 1282
"http://\241oo!/bar?y=\344\366\374" # Uses: 1286
"http://fo\377\377\377\377\377\377\377\377Q'\035\374" # Uses: 1264
"\023\000\000\000\000\000\000\000" # Uses: 1302
"1D" # Uses: 1280
"\377\377\377\377\377\377\377\026" # Uses: 1209
"http://foo!/bar?y=\351\366\374" # Uses: 1117
"http://f:o!/bar?y=\344\366\374" # Uses: 1230
"http://foo!/bar?p=\344\366\374" # Uses: 1122
"http:2/foo!/bar?y=\344\366\374" # Uses: 1113
"\0013" # Uses: 1198
"http://\232\220\220\260/bar?y=\344\366\374" # Uses: 1124
"\003\252\252\252\252\252\252\252" # Uses: 1202
"http:/\321\223ooP/bar?y=\344\366\374" # Uses: 1075
"\000\000\000\024" # Uses: 1150
"5\001" # Uses: 1126
"\010\000\000\000\000\000\000\000" # Uses: 955
"B:5\307" # Uses: 1024
"\002\377\377\377\377\377\377\377" # Uses: 940
"\000\000" # Uses: 929
"http://foo!/bar?Te-Co" # Uses: 887
"- Co0" # Uses: 844
"\000\000\000\000\000\000\000\015" # Uses: 847
"http://foo!/bar?y=\344\365\374" # Uses: 849
"x0=oca" # Uses: 856
"\3451" # Uses: 834
"+xt\377 :" # Uses: 793
"\377\377\377\177ot o` fu b" # Uses: 742
"ht\223\217://foo!/bar?y=\344\366\374" # Uses: 664
"\377\377\377\377\377\377\377I" # Uses: 554
"\317\000\000\000\000\000\000\000" # Uses: 527
"\377\377\377\377\377\377\377\013" # Uses: 509
"xHT1 301:" # Uses: 535
"ht\0013://foo!/bar?y=\344\366\374" # Uses: 459
"http://foo!/bar?y=\344\362\374" # Uses: 454
"htrfl\213\232\375nt-LeH\324Tn" # Uses: 467
"\377\377\377\004" # Uses: 495
"\377\377\377\377\377\377\377\023" # Uses: 467
"httpxved\222n:/bar?y=\344\366\374" # Uses: 396
"http:/of/o!/bar?y=\344\366\374" # Uses: 400
"\377\377\377\377\377\377\377\035" # Uses: 374
"http://foo!/bar?y\313\344\366\374" # Uses: 392
"http:ont2.1 301 Moved" # Uses: 263
"\177\377\377\377\377\377\377\371" # Uses: 293
"\001\000\000\000\000\000\000\020" # Uses: 275
"ht!p://foo!/bar?y=\344\366\374" # Uses: 232
"ion:xt:" # Uses: 250
"\001/" # Uses: 183
"http:ont1.1 301 Moved" # Uses: 86
"\377\377\377\377\377\377\377\007" # Uses: 57
###### End of recommended dictionary. ######
Done 3456710 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.AaR6ZCZyWO corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.LsxNkrQ6cr corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\025" # Uses: 1667
"nt-Leneth: 2" # Uses: 1627
"\253\252\252\252\252\252\252\012" # Uses: 1644
"\212r\015\360" # Uses: 1642
"\322\355\035\266" # Uses: 1660
"\001\000\000\000\000\000\000\010" # Uses: 1624
"\377\377\377\377\377\377\377[" # Uses: 1552
"\377\377\377\377\377\377\017\003" # Uses: 1569
"\000\000\000\000\000\000\000\023" # Uses: 1527
"\005UUUUUUU" # Uses: 1488
"\377\377\003\000\000\000\000\000" # Uses: 1501
"\377\011" # Uses: 1479
"\004UUUUUUU" # Uses: 1476
"\227\212]\261" # Uses: 1450
"\010\000\000\000" # Uses: 1509
"\001\000" # Uses: 1414
"\377\377\377\377\377\377\377," # Uses: 1366
"82" # Uses: 1419
"load" # Uses: 1413
"\022\2234\014" # Uses: 1384
"98" # Uses: 1473
"\000\000\000\011" # Uses: 1405
"99" # Uses: 1320
"\215\327><" # Uses: 1351
"P\370\362\016" # Uses: 1344
"\377\377\377\377\377\377?\000" # Uses: 1366
"\006\000\000\000" # Uses: 1361
"111111111111111\004UUUUUU;)11-Length\004\006\006 20" # Uses: 1260
"4~" # Uses: 1197
"\000\000\000\000\000\000\000\363" # Uses: 1241
"C\000\000\000\000\000\000\000" # Uses: 1154
"\001\000\000\000\000\000\000\001" # Uses: 1152
"111111111111111\004UUUUUU1)11-Length:0/ 9=" # Uses: 1049
"\000\000" # Uses: 1088
".h" # Uses: 1065
"'n 2" # Uses: 1021
"\000\000\000\000\000\000\001\211" # Uses: 972
"\313\323\004h" # Uses: 898
"\227\243\232\244" # Uses: 920
"3~" # Uses: 878
"1\000\000\000\000\000\000\000" # Uses: 902
"HE\340\231" # Uses: 926
"\377\377\377\377\377\377\377?" # Uses: 913
"UUUUUUU\005" # Uses: 881
"\264\321\276\314" # Uses: 855
"\001\000\000\000\000\000\004v" # Uses: 856
"\324LUK" # Uses: 843
"\377\377\377\006" # Uses: 756
"J\000\000\000\000\000\000\000" # Uses: 772
"\004\000\000\000" # Uses: 729
"VX'\324" # Uses: 763
"\000\022" # Uses: 675
"S\000\000\000\000\000\000\000" # Uses: 687
"k\012\237\327" # Uses: 641
"4K" # Uses: 652
"/on: : 1" # Uses: 619
"\226\356\267\371" # Uses: 616
"\377\377\377\377\377\377\377\177" # Uses: 597
"\000\305\221X" # Uses: 588
"\377\377\377\377\377\377\377$" # Uses: 517
"\311\005\000\000\000\000\000\000" # Uses: 497
"\025\0318\032" # Uses: 519
"11!111111111110\004UUUUUU!)11-Length:0/ 9=" # Uses: 450
"\314\0261\037" # Uses: 448
"( 3" # Uses: 475
"\001\000\000\000\000\000\006\031" # Uses: 421
"\377\377\377\377\377\377\377\015" # Uses: 385
"4\3364K" # Uses: 336
"\000\000\000\000\000\000\000]" # Uses: 296
"\377\377\377\003" # Uses: 296
"40" # Uses: 290
"W\354\036\354" # Uses: 246
"w\332Yp" # Uses: 273
"\377\377\377\377\377\377\377/" # Uses: 223
"\013\01311" # Uses: 162
"\377\377\377\377\377\377\377\000" # Uses: 130
"\000\000\000\000\000\000\000\001" # Uses: 86
"-\000\000\000\000\000\000\000" # Uses: 12
###### End of recommended dictionary. ######
Done 2400550 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.LsxNkrQ6cr corpus/http_stream_parser`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.qrNqbwkWEL corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"\376\377\377\377\377\377\377\373" # Uses: 1792
"NtAfter" # Uses: 1797
"\377\377\377\377\377\377\377\200" # Uses: 1719
", []," # Uses: 1774
"smell" # Uses: 1765
"BlockedSPrsi" # Uses: 1610
"\377\377\377*" # Uses: 1814
"\004\000\000\000\000\000\000\000" # Uses: 1723
"\377\377\377\377\377\377\377y" # Uses: 1673
"\000\000\000\000\000\000\001-" # Uses: 1672
"\377\377\377\377\377\377\377\242" # Uses: 1705
", [],Not" # Uses: 1615
"SequenccAf" # Uses: 1609
"NotAftnumber" # Uses: 1536
"\321/\001\000" # Uses: 1682
"N\000\000\000" # Uses: 1577
"Versio" # Uses: 1537
"\376\377\377\177\000\000\000\000" # Uses: 1518
"Blobkersion" # Uses: 1478
"Con0entT" # Uses: 1556
"\000\000\000\000\000\000\000\027" # Uses: 1427
"morl" # Uses: 1597
"'\000\000\000\000\000\000\000" # Uses: 1514
"\000\000\000\000\000\000\000\005" # Uses: 1422
"~otAftndSPrsion" # Uses: 1289
"NotAftnumbe" # Uses: 1301
"Seauence" # Uses: 1300
"\377\377\377\374" # Uses: 1373
"\015\314\314\313" # Uses: 1300
"\001\000\000\000\000\000\000\013" # Uses: 1227
"Blquenc_ce" # Uses: 1217
"\016\000\000\000\000\000\000\000" # Uses: 1222
", [],NotAf" # Uses: 1209
"Blockn1entType" # Uses: 1085
"Blockn1entTyp" # Uses: 1163
"BlntTyp" # Uses: 1198
"y\003\000\000\000\000\000\000" # Uses: 1090
"SequeAter" # Uses: 1084
"Blockeencce" # Uses: 1040
"\001\000\000\000\000\000\000\010" # Uses: 982
"\014\314\314\313" # Uses: 1025
"\376\377\377\353" # Uses: 995
"NotAA" # Uses: 970
"#\000\000\000" # Uses: 1035
"\313\314\314\014" # Uses: 960
"\370\343V\035" # Uses: 944
"BlockSe" # Uses: 855
"Con1entType" # Uses: 843
"NotAfte" # Uses: 880
"NotAftnumbeo" # Uses: 743
"BlockedSPrs" # Uses: 770
"NotAftnumbeoc" # Uses: 744
"&\000\000\000\000\000\000\000" # Uses: 697
"DotAftnumbeockn1entType" # Uses: 667
"BlockedSPrsieo" # Uses: 579
"\"\000\000\000\000\000\000\000" # Uses: 634
"Con1entTypNotA" # Uses: 557
"Seq5e+uenCon1en" # Uses: 547
"\000\000\000\000\000\000\000 " # Uses: 570
"$\000\000\000\000\000\000\000" # Uses: 509
"NotAuntfmber" # Uses: 478
"\373\377\377\377" # Uses: 506
"\357\277\275\357\277\275\357\277\275\357\277" # Uses: 465
"LNotCon1" # Uses: 425
"\377\377\377\347" # Uses: 499
"\377\377\000\353" # Uses: 457
"\001\000\0009" # Uses: 405
"BlockedSTrsio" # Uses: 367
"ce" # Uses: 385
"\312\314\314\014" # Uses: 331
"NotAftnumb" # Uses: 280
"\367\377\377\377" # Uses: 278
"Sequene" # Uses: 213
",,[ ]NotAfter" # Uses: 111
", [],NotAfmber" # Uses: 54
"\000\000\0009" # Uses: 50
"FotAftnudSPrsion" # Uses: 44
"Con1entTy" # Uses: 38
###### End of recommended dictionary. ######
Done 5706701 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.qrNqbwkWEL corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.vTH0tmNOab corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#1750963	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 70038 rss: 42Mb L: 354/1600 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#1765788	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 70631 rss: 42Mb L: 353/1600 MS: 5 EraseBytes-ChangeBinInt-EraseBytes-CopyPart-CrossOver-
#1767040	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 70681 rss: 42Mb L: 352/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\236\001\000\000\000\000\000\000"-
#1784293	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 71371 rss: 42Mb L: 672/1600 MS: 3 ChangeByte-InsertByte-EraseBytes-
#2097152	pulse  cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 69905 rss: 42Mb
#2217065	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 71518 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#2221173	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 69411 rss: 42Mb L: 896/1600 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#2502946	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 71512 rss: 42Mb L: 256/1600 MS: 3 CMP-ChangeASCIIInt-EraseBytes- DE: "\001\000\000\010"-
#2505888	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 69608 rss: 42Mb L: 255/1600 MS: 2 ChangeByte-EraseBytes-
#2507339	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 69648 rss: 42Mb L: 228/1600 MS: 1 EraseBytes-
#2508761	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 69687 rss: 42Mb L: 117/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#2517167	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 69921 rss: 42Mb L: 104/1600 MS: 1 EraseBytes-
#2523776	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 70104 rss: 42Mb L: 103/1600 MS: 4 ShuffleBytes-EraseBytes-ShuffleBytes-PersAutoDict- DE: "\000\000\000\000\000\000\000\010"-
#2539211	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 70533 rss: 42Mb L: 98/1600 MS: 5 CopyPart-CrossOver-ShuffleBytes-ShuffleBytes-EraseBytes-
#2614170	REDUCE cov: 187 ft: 585 corp: 104/22Kb lim: 4096 exec/s: 70653 rss: 42Mb L: 96/1600 MS: 4 InsertRepeatedBytes-CMP-EraseBytes-InsertByte- DE: "\000\000\000\000\000\000\000\004"-
#2816836	REDUCE cov: 187 ft: 586 corp: 105/23Kb lim: 4096 exec/s: 70420 rss: 42Mb L: 1344/1600 MS: 1 CrossOver-
#2998142	NEW    cov: 187 ft: 587 corp: 106/24Kb lim: 4096 exec/s: 69724 rss: 42Mb L: 864/1600 MS: 1 PersAutoDict- DE: "\002\000"-
#3888225	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69432 rss: 42Mb L: 97/1600 MS: 3 ChangeByte-InsertByte-CMP- DE: "\010\000\000\000"-
#3899169	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69628 rss: 42Mb L: 286/1600 MS: 4 ShuffleBytes-ChangeASCIIInt-ShuffleBytes-EraseBytes-
#3904075	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69715 rss: 42Mb L: 258/1600 MS: 1 EraseBytes-
#4043160	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69709 rss: 42Mb L: 256/1600 MS: 5 CrossOver-ChangeASCIIInt-EraseBytes-ChangeByte-CMP- DE: "\013\000\000\000\000\000\000\000"-
#4194304	pulse  cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69905 rss: 42Mb
#4649657	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69397 rss: 42Mb L: 640/1600 MS: 2 ShuffleBytes-EraseBytes-
#5130430	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69330 rss: 42Mb L: 175/1600 MS: 3 ChangeByte-EraseBytes-ChangeBinInt-
#5132780	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69361 rss: 42Mb L: 167/1600 MS: 5 CopyPart-ShuffleBytes-PersAutoDict-ChangeASCIIInt-EraseBytes- DE: "\236\001\000\000\000\000\000\000"-
#5142441	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69492 rss: 42Mb L: 160/1600 MS: 1 EraseBytes-
#5239439	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69859 rss: 42Mb L: 107/1600 MS: 3 CrossOver-InsertByte-EraseBytes-
#5261065	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69224 rss: 42Mb L: 98/1600 MS: 1 EraseBytes-
#5295166	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 69673 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#5919606	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 68832 rss: 42Mb L: 1408/1600 MS: 5 EraseBytes-EraseBytes-InsertByte-CopyPart-InsertRepeatedBytes-
#7867031	REDUCE cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 68408 rss: 42Mb L: 1382/1600 MS: 5 ChangeByte-EraseBytes-InsertRepeatedBytes-InsertRepeatedBytes-CMP- DE: "T\000\000\000\000\000\000\000"-
#8251796	DONE   cov: 187 ft: 588 corp: 107/24Kb lim: 4096 exec/s: 68196 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 17632
"\001\000" # Uses: 17801
"\377\377" # Uses: 17327
"\000\000\000\000\000\000\000\000" # Uses: 17306
"\001\000\000\000\000\000\000\011" # Uses: 17486
"\007\000\000\000" # Uses: 17736
"\204|R\235\242*\000\000" # Uses: 17726
" \000\000\000\000\000\000\000" # Uses: 17738
"\377\377\377\030" # Uses: 17753
"\000\000\000\010" # Uses: 17787
"\001\000\000\000" # Uses: 17778
"\000\000\000\000" # Uses: 17622
"\003\000\000\000\000\000\000\000" # Uses: 17704
"\010\377\377\377\377\377\377\377" # Uses: 17688
"\377\377\377\377\377\377\377\026" # Uses: 17624
"VUUUUUU\005" # Uses: 17523
"\000\000\000\000\000\000\000\037" # Uses: 17806
"\001\000\000\000\000\000\000\000" # Uses: 17628
"\001\000\000\000\000\000\0001" # Uses: 17786
"\004UUUUUUV" # Uses: 17453
"@uth" # Uses: 17598
"\030\000\000\000\000\000\000\000" # Uses: 17654
"\213\000\000\000\000\000\000\000" # Uses: 17232
"\000\000\000\000\000\000\000\010" # Uses: 17495
"\005\000\000\000" # Uses: 17724
"\377\377\377\377\377\377\377\201" # Uses: 17291
"\016\000\000\000\000\000\000\000" # Uses: 17386
"\236\001\000\000\000\000\000\000" # Uses: 17568
"\377\377\377\376" # Uses: 17744
"\005UUUUUUV" # Uses: 17221
"\377\377\377\377\377\377\377\377" # Uses: 17642
"\001\000\000\000\000\000\000\020" # Uses: 17252
"\377\377\376\377\377\000\331:" # Uses: 17453
"\002\000" # Uses: 17413
"\007\000\000\000\000\000\000\000" # Uses: 17467
"\376\377\377\376" # Uses: 17252
"\377\007" # Uses: 17543
"\000\000" # Uses: 15377
"\002\000\000\000\000\000\000\000" # Uses: 14353
"`\000\000\000\000\000\000\000" # Uses: 13737
"\001\000\000\010" # Uses: 11609
"\000\000\000\000\000\000\000\004" # Uses: 11383
"\010\000\000\000" # Uses: 8810
"\013\000\000\000\000\000\000\000" # Uses: 8404
"T\000\000\000\000\000\000\000" # Uses: 750
###### End of recommended dictionary. ######
Done 8251796 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.vTH0tmNOab corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.N6HXgVOzVh corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#7003704	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64849 rss: 42Mb L: 41/4076 MS: 1 EraseBytes-
#7050097	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64679 rss: 42Mb L: 496/4076 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#7125290	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64775 rss: 42Mb L: 223/4076 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#7140177	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64910 rss: 42Mb L: 146/4076 MS: 2 CrossOver-EraseBytes-
#7185323	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64732 rss: 42Mb L: 66/4076 MS: 1 EraseBytes-
#7186554	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64743 rss: 42Mb L: 79/4076 MS: 1 EraseBytes-
#7196780	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64835 rss: 42Mb L: 378/4076 MS: 1 EraseBytes-
#7219158	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 65037 rss: 42Mb L: 2959/4076 MS: 3 CrossOver-ChangeByte-EraseBytes-
#7328343	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64852 rss: 42Mb L: 879/4076 MS: 5 CMP-InsertByte-ChangeByte-CopyPart-EraseBytes- DE: "\001\014\01261.1.4."-
#7354972	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64517 rss: 42Mb L: 860/4076 MS: 4 ChangeBinInt-InsertByte-InsertByte-EraseBytes-
#7382564	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64759 rss: 42Mb L: 858/4076 MS: 2 InsertByte-EraseBytes-
#7485525	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64530 rss: 42Mb L: 99/4076 MS: 1 EraseBytes-
#7486651	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64540 rss: 42Mb L: 290/4076 MS: 1 EraseBytes-
#7490944	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64577 rss: 42Mb L: 1716/4076 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#7526874	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64886 rss: 42Mb L: 663/4076 MS: 5 ShuffleBytes-InsertByte-CMP-CrossOver-EraseBytes- DE: "/\001\014\202\010-0.72.72.72.9223372036854775752.72.72.72.72.35.82432897.530"-
#7537812	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64981 rss: 42Mb L: 220/4076 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#7560348	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64618 rss: 42Mb L: 3452/4076 MS: 1 EraseBytes-
#7603839	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64990 rss: 42Mb L: 181/4076 MS: 1 EraseBytes-
#7630593	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64666 rss: 42Mb L: 65/4076 MS: 4 ChangeBit-ChangeBinInt-ChangeByte-EraseBytes-
#7653990	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64864 rss: 42Mb L: 648/4076 MS: 2 ChangeByte-EraseBytes-
#7681543	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64550 rss: 42Mb L: 136/4076 MS: 3 CrossOver-CopyPart-EraseBytes-
#7686594	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64593 rss: 42Mb L: 57/4076 MS: 1 EraseBytes-
#7719390	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64868 rss: 42Mb L: 849/4076 MS: 1 EraseBytes-
#7720047	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64874 rss: 42Mb L: 838/4076 MS: 2 PersAutoDict-EraseBytes- DE: "\000\021"-
#7725486	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64920 rss: 42Mb L: 10/4076 MS: 4 InsertByte-EraseBytes-ShuffleBytes-CrossOver-
#7730203	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64959 rss: 42Mb L: 638/4076 MS: 2 ShuffleBytes-EraseBytes-
#7738252	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64485 rss: 42Mb L: 282/4076 MS: 4 InsertByte-InsertByte-ChangeBit-EraseBytes-
#7792948	REDUCE cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64941 rss: 42Mb L: 367/4076 MS: 1 EraseBytes-
#7797853	DONE   cov: 435 ft: 695 corp: 133/29Kb lim: 4096 exec/s: 64445 rss: 42Mb
###### Recommended dictionary. ######
"\014\005128" # Uses: 21667
"\377\002" # Uses: 22936
"\017\000\000 " # Uses: 21991
"\006\000\000\000" # Uses: 22245
"\001\000\000\000\000\000\000%" # Uses: 20611
"B\221\001\000\000\000\000\000" # Uses: 20635
"\177\000" # Uses: 22968
"\332K/\001\014" # Uses: 21427
"35.44.1.16258.12.5.57.56.53.8" # Uses: 16197
" \000\000\000\000\000\000\000" # Uses: 20723
"\377\377" # Uses: 22565
"\001\000\000\000\000\000\0018" # Uses: 20447
"\377\377\377\377\377\377\377\377" # Uses: 20513
"\000\000\000\000" # Uses: 21528
"\376\377\377\374" # Uses: 21629
"\001\000\000\005" # Uses: 21174
"\201\000\000\000" # Uses: 20899
"\000\020" # Uses: 21537
"\0019" # Uses: 20947
"\233\000\000\000\000\000\000\000" # Uses: 18840
"\000\200" # Uses: 20337
"\000\012" # Uses: 20358
"\001\012" # Uses: 19721
"\000\036" # Uses: 19678
"\377\377\377\377\377\377\377\005" # Uses: 17458
"1\0370\035\006\012+\006\001\004\001\202\332K/" # Uses: 14428
"|\001\000\000" # Uses: 16407
"\000\000\000\002" # Uses: 13819
"\361\000\000\000\000\000\000\000" # Uses: 12630
"\004\000" # Uses: 12687
"+\006\001\004\001\202\332K/\001\014" # Uses: 10641
"\377\377\377\020" # Uses: 11793
"\357\006\000\000\000\000\000\000" # Uses: 10761
"\001\000\000\000\000\000\010\000" # Uses: 10094
"\001\000\000\000\377\377\377\377" # Uses: 9087
"12.5.49.50" # Uses: 4824
"\027\000" # Uses: 4872
"\000\021" # Uses: 4661
"\377\177" # Uses: 4467
"\320\005\000\000\000\000\000\000" # Uses: 4122
"\001\367" # Uses: 4270
"125.1.3456.0.0.0.0.47.0.0.5056" # Uses: 3025
"48" # Uses: 2123
"\377\377\377\377\377\377\006," # Uses: 1624
"\000\000\000\000\000\000\007 " # Uses: 1543
"%\007\000\000\000\000\000\000" # Uses: 1522
"\001\014\01261.1.4." # Uses: 829
"/\001\014\202\010-0.72.72.72.9223372036854775752.72.72.72.72.35.82432897.530" # Uses: 329
###### End of recommended dictionary. ######
Done 7797853 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.N6HXgVOzVh corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.vmc3lenlnN corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"uq" # Uses: 37974
"\007\000\000\200" # Uses: 37755
"\020\000\000 " # Uses: 37597
"\376\377\377\377\377\377\377\377" # Uses: 37712
"\240\004\023" # Uses: 37832
"\002\000\000\200" # Uses: 37668
"?\000\000\036" # Uses: 37691
"U\004\020" # Uses: 37623
"\006\000\000\000" # Uses: 37517
"\022\000" # Uses: 37602
"es" # Uses: 37268
"\006\377\377\377\377\377\377\377" # Uses: 36787
"\022\000\000\000\000\000\000\000" # Uses: 36557
"\001\000\000\032" # Uses: 36979
"\240\004\006" # Uses: 36872
"\220\000\000\000\000\000\000\000" # Uses: 36767
"\377\377\377\013" # Uses: 36652
"\004\000\000\240" # Uses: 36738
"\241\000\000\004" # Uses: 36523
"A\000\000\015" # Uses: 36810
"cali\017\000\000 0\"" # Uses: 36761
"\014\000\000\000" # Uses: 36591
"\001\000\000\000\000\000\000\035" # Uses: 36151
"*\000\000\000\000\000\000\000" # Uses: 36122
"am" # Uses: 35971
"\344\215\241\343\201\251\340\274\200 \343\200\242" # Uses: 35605
"\377\377\377\377\377\377\377\016" # Uses: 35801
"U\0042" # Uses: 36127
"\212\377\037\300" # Uses: 35995
"\377\377\377\377\377\377\377*" # Uses: 35579
"\000\000\000\000\000\000\000@" # Uses: 35830
"\020\000\000\000" # Uses: 35964
"\027\000\000\000\000\000\000\000" # Uses: 34739
"/\000\000\000\000\000\000\000" # Uses: 35137
"\001\012" # Uses: 35016
"US" # Uses: 34902
"\375\320" # Uses: 34977
"ae" # Uses: 34686
"\016\000\000\000" # Uses: 34744
"\000\000\000\000\000\000\000\012" # Uses: 33825
"u[" # Uses: 33557
".=" # Uses: 32504
"\201\000\000\001" # Uses: 32061
"\000\200" # Uses: 32177
"\033\002\000" # Uses: 32303
"\033\000\000@" # Uses: 31677
".xal=pmxe" # Uses: 30995
"!\000\000\017" # Uses: 30871
"\003\000\000\000\000\000\000\000" # Uses: 30428
"\013\000\000\200" # Uses: 30671
"\001\000\001\235" # Uses: 30560
"\201\000" # Uses: 30189
"zs" # Uses: 29733
"\000\000\000\004" # Uses: 29236
"U2\006" # Uses: 29427
" \000\000\017" # Uses: 29287
"R\000" # Uses: 28926
"@\000\000\033" # Uses: 28307
"\023\006\004" # Uses: 27879
"\377\377\377\005" # Uses: 26064
"\004\006U" # Uses: 25852
"\351\000\000\000" # Uses: 25459
"\001\000\000\012" # Uses: 25349
"\344\215\2410\357\274\242\340\254\260\342\200\202" # Uses: 25150
"\002\000\000\000\000\000\000\000" # Uses: 24803
"l\002\000\000\000\000\000\000" # Uses: 24464
"\377\377\377\377\377\377\377\356" # Uses: 24691
"U\004]" # Uses: 22084
"\000\000\000\017" # Uses: 21222
"U\366\370" # Uses: 20687
"\001\000\000\000\000\000\000\001" # Uses: 17991
"california" # Uses: 17500
"\001\200" # Uses: 17593
"mountain view" # Uses: 17258
"\004\000\000\200" # Uses: 15496
"cali\017 \000\210 \357" # Uses: 12144
"de" # Uses: 12019
"\377\377\377\010" # Uses: 4501
###### End of recommended dictionary. ######
Done 49162838 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.vmc3lenlnN corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.Qp8rUHPbQ2 corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#32666222	REDUCE cov: 448 ft: 740 corp: 139/15022b lim: 4580 exec/s: 1126421 rss: 42Mb L: 559/2128 MS: 1 EraseBytes-
#33554432	pulse  cov: 448 ft: 740 corp: 139/15022b lim: 4580 exec/s: 1118481 rss: 42Mb
#33650028	REDUCE cov: 448 ft: 740 corp: 139/15021b lim: 4580 exec/s: 1121667 rss: 42Mb L: 32/2128 MS: 1 EraseBytes-
#34437331	REDUCE cov: 448 ft: 740 corp: 139/15017b lim: 4580 exec/s: 1110881 rss: 42Mb L: 319/2128 MS: 3 CrossOver-EraseBytes-CopyPart-
#36549077	REDUCE cov: 448 ft: 741 corp: 140/15335b lim: 4580 exec/s: 1107547 rss: 42Mb L: 318/2128 MS: 1 CopyPart-
#36566220	REDUCE cov: 448 ft: 741 corp: 140/15320b lim: 4580 exec/s: 1108067 rss: 42Mb L: 2113/2113 MS: 3 EraseBytes-ShuffleBytes-CopyPart-
#37199111	NEW    cov: 448 ft: 742 corp: 141/15638b lim: 4580 exec/s: 1094091 rss: 42Mb L: 318/2113 MS: 1 CopyPart-
#37318522	NEW    cov: 448 ft: 743 corp: 142/15957b lim: 4580 exec/s: 1097603 rss: 42Mb L: 319/2113 MS: 1 InsertByte-
#38034528	REDUCE cov: 448 ft: 743 corp: 142/15945b lim: 4580 exec/s: 1118662 rss: 42Mb L: 2101/2101 MS: 1 EraseBytes-
#39526034	NEW    cov: 448 ft: 747 corp: 143/16215b lim: 4580 exec/s: 1097945 rss: 42Mb L: 270/2101 MS: 1 CMP- DE: "\010\000\000\000\000\000\000\000"-
#39883396	REDUCE cov: 448 ft: 747 corp: 143/16208b lim: 4580 exec/s: 1107872 rss: 42Mb L: 2094/2094 MS: 2 EraseBytes-InsertRepeatedBytes-
#40564368	REDUCE cov: 448 ft: 747 corp: 143/16200b lim: 4580 exec/s: 1096334 rss: 42Mb L: 551/2094 MS: 2 CrossOver-EraseBytes-
#40917763	REDUCE cov: 448 ft: 747 corp: 143/16195b lim: 4580 exec/s: 1105885 rss: 42Mb L: 546/2094 MS: 5 ChangeBit-ShuffleBytes-PersAutoDict-ChangeByte-EraseBytes- DE: "\000\000\000\000\000\000\000\022"-
#41494099	REDUCE cov: 448 ft: 747 corp: 143/16189b lim: 4580 exec/s: 1091949 rss: 42Mb L: 2088/2088 MS: 1 EraseBytes-
#43459890	REDUCE cov: 448 ft: 747 corp: 143/16143b lim: 4580 exec/s: 1114356 rss: 42Mb L: 273/2088 MS: 1 EraseBytes-
#45052476	REDUCE cov: 448 ft: 747 corp: 143/16142b lim: 4580 exec/s: 1098840 rss: 42Mb L: 43/2088 MS: 1 EraseBytes-
#45418173	REDUCE cov: 448 ft: 747 corp: 143/16140b lim: 4580 exec/s: 1107760 rss: 42Mb L: 298/2088 MS: 2 CopyPart-EraseBytes-
#47412384	REDUCE cov: 448 ft: 747 corp: 143/16138b lim: 4580 exec/s: 1102613 rss: 42Mb L: 358/2088 MS: 1 EraseBytes-
#50084665	NEW    cov: 448 ft: 751 corp: 144/16Kb lim: 4580 exec/s: 1112992 rss: 42Mb L: 318/2088 MS: 1 CopyPart-
#53239556	REDUCE cov: 448 ft: 751 corp: 144/16Kb lim: 4580 exec/s: 1109157 rss: 42Mb L: 155/2088 MS: 1 EraseBytes-
#54817823	NEW    cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1096356 rss: 42Mb L: 87/2088 MS: 2 PersAutoDict-InsertRepeatedBytes- DE: "\010\000\000\000\000\000\000\000"-
#56584339	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1109496 rss: 42Mb L: 153/2088 MS: 1 EraseBytes-
#59312460	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1098378 rss: 42Mb L: 530/2088 MS: 1 EraseBytes-
#60540489	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1100736 rss: 42Mb L: 217/2088 MS: 4 ShuffleBytes-ChangeASCIIInt-CrossOver-EraseBytes-
#62172370	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1090743 rss: 42Mb L: 506/2088 MS: 1 EraseBytes-
#62356181	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1093968 rss: 42Mb L: 63/2088 MS: 1 EraseBytes-
#67108864	pulse  cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1100145 rss: 42Mb
#67865952	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1094612 rss: 42Mb L: 132/2088 MS: 1 EraseBytes-
#69175976	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1098031 rss: 42Mb L: 92/2088 MS: 4 PersAutoDict-PersAutoDict-EraseBytes-ChangeBit- DE: "\001\000\000\000\000\000\000\000"-"\010\000\000\000\000\000\000\000"-
#70344722	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1099136 rss: 42Mb L: 204/2088 MS: 1 EraseBytes-
#70929979	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1091230 rss: 42Mb L: 91/2088 MS: 2 ChangeByte-EraseBytes-
#71933085	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1106662 rss: 42Mb L: 90/2088 MS: 1 EraseBytes-
#73202808	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1092579 rss: 42Mb L: 87/2088 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#76235985	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1104869 rss: 42Mb L: 84/2088 MS: 2 InsertByte-EraseBytes-
#76248912	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1105056 rss: 42Mb L: 202/2088 MS: 2 EraseBytes-InsertByte-
#80006533	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1095979 rss: 42Mb L: 151/2088 MS: 1 EraseBytes-
#86099727	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1103842 rss: 42Mb L: 281/2088 MS: 4 CopyPart-InsertByte-ShuffleBytes-EraseBytes-
#86265508	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1091968 rss: 42Mb L: 271/2088 MS: 1 EraseBytes-
#86497040	REDUCE cov: 448 ft: 755 corp: 145/16Kb lim: 4580 exec/s: 1094899 rss: 42Mb L: 267/2088 MS: 2 ChangeBinInt-EraseBytes-
#88192781	NEW    cov: 448 ft: 756 corp: 146/16Kb lim: 4580 exec/s: 1102409 rss: 42Mb L: 326/2088 MS: 1 PersAutoDict- DE: "\010\000\000\000\000\000\000\000"-
#88534473	REDUCE cov: 448 ft: 756 corp: 146/16Kb lim: 4580 exec/s: 1093018 rss: 42Mb L: 55/2088 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#90353147	REDUCE cov: 448 ft: 756 corp: 146/16Kb lim: 4580 exec/s: 1101867 rss: 42Mb L: 259/2088 MS: 4 ShuffleBytes-InsertRepeatedBytes-EraseBytes-InsertByte-
#92455053	REDUCE cov: 448 ft: 756 corp: 146/16Kb lim: 4580 exec/s: 1100655 rss: 42Mb L: 256/2088 MS: 1 EraseBytes-
#94642274	REDUCE cov: 448 ft: 756 corp: 146/16Kb lim: 4580 exec/s: 1100491 rss: 42Mb L: 246/2088 MS: 1 EraseBytes-
#95403965	REDUCE cov: 448 ft: 756 corp: 146/16Kb lim: 4580 exec/s: 1096597 rss: 42Mb L: 245/2088 MS: 1 EraseBytes-
#104350646	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1098427 rss: 42Mb L: 217/2088 MS: 1 CMP- DE: "\003\000\000\000\000\000\000\000"-
#104595148	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1101001 rss: 42Mb L: 137/2088 MS: 2 CopyPart-EraseBytes-
#105062561	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1094401 rss: 42Mb L: 243/2088 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#105409073	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1098011 rss: 42Mb L: 127/2088 MS: 2 EraseBytes-CopyPart-
#107473736	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1096670 rss: 42Mb L: 314/2088 MS: 3 CopyPart-ChangeBinInt-EraseBytes-
#108926941	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1100272 rss: 42Mb L: 57/2088 MS: 5 CopyPart-ShuffleBytes-EraseBytes-ChangeByte-EraseBytes-
#109219527	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1092195 rss: 42Mb L: 47/2088 MS: 1 EraseBytes-
#112547410	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1092693 rss: 42Mb L: 31/2088 MS: 3 EraseBytes-ChangeBit-PersAutoDict- DE: "\001\000\000\000\000\000\000\000"-
#112763836	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1094794 rss: 42Mb L: 29/2088 MS: 1 EraseBytes-
#115638972	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1101323 rss: 42Mb L: 26/2088 MS: 1 EraseBytes-
#116741328	REDUCE cov: 448 ft: 758 corp: 147/16Kb lim: 4580 exec/s: 1101333 rss: 42Mb L: 499/2088 MS: 1 EraseBytes-
#119889440	NEW    cov: 448 ft: 761 corp: 148/16Kb lim: 4580 exec/s: 1099903 rss: 42Mb L: 105/2088 MS: 2 ChangeBit-InsertRepeatedBytes-
#121692276	REDUCE cov: 448 ft: 761 corp: 148/16Kb lim: 4580 exec/s: 1096326 rss: 42Mb L: 25/2088 MS: 1 EraseBytes-
#125225488	REDUCE cov: 448 ft: 761 corp: 148/16Kb lim: 4580 exec/s: 1098469 rss: 42Mb L: 184/2088 MS: 2 EraseBytes-CopyPart-
#130617084	NEW    cov: 448 ft: 762 corp: 149/16Kb lim: 4580 exec/s: 1097622 rss: 42Mb L: 113/2088 MS: 1 PersAutoDict- DE: "\010\000\000\000\000\000\000\000"-
#132327739	DONE   cov: 448 ft: 762 corp: 149/16Kb lim: 4580 exec/s: 1093617 rss: 42Mb
###### Recommended dictionary. ######
"@NCP" # Uses: 866881
"\001\000\000\000\000\000\000\003" # Uses: 859663
"\000\000\000\000\000\000\000\022" # Uses: 862689
"NCA0" # Uses: 865011
"\000\000\000\000\000\000\000\000" # Uses: 858948
")CNP" # Uses: 863363
"\001\000\000\000\000\000\000\004" # Uses: 855598
"\313\313\313\313" # Uses: 858320
"\020\000\000\000\000\000\000\000" # Uses: 847057
"\001\000\000\000\000\000\000\000" # Uses: 842412
"ONCA" # Uses: 843474
"\000\251\014\000" # Uses: 828504
"\377\377\377\377\377\377\377\034" # Uses: 782903
"\005\000\000\000\000\000\000\000" # Uses: 766089
"\010\000\000\000\000\000\000\000" # Uses: 574071
"\003\000\000\000\000\000\000\000" # Uses: 165378
###### End of recommended dictionary. ######
Done 132327739 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.Qp8rUHPbQ2 corpus/net_process_statements`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.rQ6t99jf8y corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\004" # Uses: 3206
"\253\002\000\000\000\000\000\000" # Uses: 3332
"\011\000\000\000\000\000\000\000" # Uses: 3281
"tenti tsermediate ca" # Uses: 3241
"4\\\262\213\035\214\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 3174
"\001\001" # Uses: 3310
"\001\000\000\232" # Uses: 3240
"U\035z" # Uses: 3180
"\177\000\000\000" # Uses: 3079
"\000\000\000\000\000\000\001\312" # Uses: 3149
"\021\000\000 " # Uses: 3104
"\002\000" # Uses: 3183
"\004\000\000\000" # Uses: 3088
"\377\002\000\000\000\000\000\000" # Uses: 3004
"\001\266" # Uses: 3041
"\234\001" # Uses: 3163
"\373\005\000\000\000\000\000\000" # Uses: 3001
"\033\000\000\000" # Uses: 3106
"\000\000\000\000\000\000\000\001" # Uses: 3105
"\001\000\000\030" # Uses: 3049
"\005\000" # Uses: 3008
"D\233\034[0\306\351\231\011fR>I\303\367s\300$\031\012" # Uses: 3068
"\000\015" # Uses: 3016
"\001\000\000\000\000\000\000O" # Uses: 2910
"\014\000\000\000\000\000\000\000" # Uses: 2882
"D\000\000\000\000\000\000\000" # Uses: 2867
"\000\000\000\240" # Uses: 2957
"\323\001\000\000\000\000\000\000" # Uses: 2884
"\001\000\000\000\000\000\001\023" # Uses: 2874
"\000\000\000\000\000\000\014\345" # Uses: 2851
"\014U\004" # Uses: 2895
"\377\377\000\"" # Uses: 2577
"?\000\000\007" # Uses: 2715
"\016\000\000\000\000\000\000\000" # Uses: 2574
"\377\377\377\013" # Uses: 2443
"U\035$" # Uses: 2517
"\177\377\377\377\377\377\377\370" # Uses: 2461
"\377\377\377\377\377\377\000/" # Uses: 2375
"\200\000\000\002" # Uses: 2381
"\353\377\377\377" # Uses: 2342
"\001\000\000\000\000\000\014\253" # Uses: 2242
"\377\234" # Uses: 2163
"W\004\003" # Uses: 1974
"\035\000" # Uses: 1901
"U\004\375" # Uses: 1984
"\007\000\000\000\000\000\000\000" # Uses: 1917
"\377\377\377\377\377\377\003\025" # Uses: 1842
"8\015\000\000\000\000\000\000" # Uses: 1887
"\177\000" # Uses: 1755
"\013\000\000\000\000\000\000\000" # Uses: 1669
"\377\377\377\377\377\377\013\304" # Uses: 1685
"~\005" # Uses: 1717
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \234\\\010\3364CI\204\224\246\231\242\034\351jP\026\017\0123\304\365lfV\024{8\204\207\367\315" # Uses: 1596
"\"\000\000\000\000\000\000\000" # Uses: 1547
"\000\000\000\014" # Uses: 1565
"\007\035\016" # Uses: 1420
",\005\000\000\000\000\000\000" # Uses: 1503
"\001\000\000\000\000\000\000\003" # Uses: 1472
"\177\014\322\225\231\266}(\013y\254 N;\035;\377e2\341" # Uses: 1454
"\001\000\0073" # Uses: 1379
"\010\001" # Uses: 1388
"\256\001" # Uses: 1302
"\002\000\000\000" # Uses: 1192
"\377\011" # Uses: 1277
"\001\000\000\020" # Uses: 1308
"\000\000\000\000\000\000\003Z" # Uses: 1172
"\024\000\000\300" # Uses: 1130
"\000\000\000\020" # Uses: 956
"\000\000\000\000\000\000\000K" # Uses: 927
"\357\001\000\000\000\000\000\000" # Uses: 873
"\251\014\000\000\000\000\000\000" # Uses: 549
"\027\000\000\000" # Uses: 378
"\377\377\377\377\377\377\377\000" # Uses: 357
"U\011\000\000\000\000\000\000" # Uses: 333
"\001\027" # Uses: 282
"\377\377\374\320" # Uses: 265
"\377\377\377\377\377\377\377\022" # Uses: 142
"t\004\000\000\000\000\000\000" # Uses: 12
###### End of recommended dictionary. ######
Done 10942554 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.rQ6t99jf8y corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.YGm3M0XzZm corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\177\000\000\000" # Uses: 20208
"\000\000\000\000\000\000\000Z" # Uses: 19571
"\000\000\000\000\000\000\000\032" # Uses: 19766
"\377\377\377\377\377\377\377#" # Uses: 19734
"\032\000\000\000\000\000\000\000" # Uses: 19569
"\377\377\377\377\377\377\377\177" # Uses: 19511
"\002\000\000\000" # Uses: 20151
"U\035%" # Uses: 19973
"\000\000\000\000\000\000\000\035" # Uses: 19523
"+\004\001" # Uses: 19916
"\000\000\000\005" # Uses: 19888
"\377\377\377\177" # Uses: 20236
"U\035\364" # Uses: 19826
"\377\377\377\027" # Uses: 20202
"\200\000\000\000" # Uses: 19906
"\000\000\000\200" # Uses: 19661
"\237\000\000\032" # Uses: 19863
"\201\001\000\000\000\000\000\000" # Uses: 19377
"\001\000\000\000\000\000\000\004" # Uses: 19556
"\000\000\000\000\000\000\000-" # Uses: 19334
"\001\000\000\240" # Uses: 19805
"\000\000\000\006" # Uses: 19617
"\020\000\000\000\000\000\000\000" # Uses: 19180
"\000\000\000\000\000\000\000\"" # Uses: 18915
"\001\000\000\000" # Uses: 19636
"\376\377\377\377\377\377\377\377" # Uses: 18976
"\001\000\000\030" # Uses: 19501
"\313\000\000\000" # Uses: 19496
"a\000\000\015" # Uses: 19737
"U\035\023" # Uses: 19269
"\237\000\000\000" # Uses: 19364
"\010\000\000\000\000\000\000\000" # Uses: 18785
"\004\000\000\000\000\000\000\000" # Uses: 18948
"U\035\027" # Uses: 19092
"\0010\003\003" # Uses: 19122
"U\035\032" # Uses: 19135
"\001\000\000\012" # Uses: 18924
"U\334\360" # Uses: 18781
"\003\000\000\000" # Uses: 18601
"\000\000" # Uses: 18623
"\001\200" # Uses: 18420
"\003\000\000\000\000\000\000\000" # Uses: 17397
"\177\000\000\012" # Uses: 17491
"#\000\000\000\000\000\000\000" # Uses: 17216
"\011\000\000\000\000\000\000\000" # Uses: 16269
"\000\000\000\000\000\000\000\007" # Uses: 16094
"\201\000\000\007" # Uses: 16376
"+\006\001\004\001\2027\024" # Uses: 15547
"\006\000\000\000" # Uses: 15743
"\377\177" # Uses: 16021
"\270\001\000\000\000\000\000\000" # Uses: 14831
"\377\377\377\377\377\377\377\210" # Uses: 14570
"\000\000\000\376" # Uses: 14764
"}\011\000\000\000\000\000\000" # Uses: 14345
"{8\217 \000\000\000\000" # Uses: 14397
"\007\000\000\200" # Uses: 14424
">\004\000\000" # Uses: 14366
"|\001" # Uses: 14476
"\377\377\377\376" # Uses: 13882
"\377\377\377\377\377\377\377Y" # Uses: 12789
"U\035\033" # Uses: 12297
"\007\000\000\000" # Uses: 11360
"\005+" # Uses: 11278
"\374\035\037" # Uses: 10487
"\017\000\000 " # Uses: 10156
"+\006\001\004\001\2027\025\012" # Uses: 9669
"\026\000\000@" # Uses: 9691
"\377\377\377\377\377\377\377P" # Uses: 9414
"\004v" # Uses: 9015
"\017\000\000`" # Uses: 8511
"\006\000\000\000\000\000\000\000" # Uses: 6373
"\377\377\003]" # Uses: 6445
"\253\331\016" # Uses: 5764
"\014\000" # Uses: 5677
"\377)" # Uses: 3972
"\003\000\000\200" # Uses: 3171
"\331\001\000\000\000\000\000\000" # Uses: 1373
"U\035-" # Uses: 1264
###### End of recommended dictionary. ######
Done 28527538 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.YGm3M0XzZm corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.lTuoicM08g corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\023" # Uses: 25205
"\022\000\000\000\000\000\000\000" # Uses: 24680
"\001\000\000\000\000\000\000\011" # Uses: 25122
"\377\377\377\377\377\377\377\364" # Uses: 25066
"\000\000\000\000\000\000\000\000" # Uses: 25069
"\177\000\000\000" # Uses: 25346
"\000\000\000\000" # Uses: 24860
"\000\000\000\200" # Uses: 25113
"\377\023" # Uses: 25176
"\000\000\000J" # Uses: 24987
"\376\320" # Uses: 25256
"\377\377\377\315" # Uses: 24692
"\001\230" # Uses: 25005
"\001\000\000\000\000\000\000\005" # Uses: 25052
"\001\006" # Uses: 25180
"9\000" # Uses: 25082
"m\000\000\000\000\000\000\000" # Uses: 24850
"\001\000" # Uses: 24894
"\376\377\377\377\377\377\377\377" # Uses: 24947
"\001\000\000\000\000\000\000\000" # Uses: 24864
"\000\200" # Uses: 25118
"\377\377\377\022" # Uses: 25105
"\001\022" # Uses: 24996
"\377\377\377\377\377\377\377\377" # Uses: 24933
"\000\000\375\320" # Uses: 24555
"\000\000\000\000\000\000\000\275" # Uses: 24660
"\377\377\377\017" # Uses: 25121
"\320\375\000\000" # Uses: 24840
"M\000\000\000" # Uses: 24738
"\377\377\374\320" # Uses: 24361
"I\000\000\000" # Uses: 24721
"\377\206" # Uses: 24872
"E\000" # Uses: 24936
"D\000" # Uses: 24754
"\376\377\000\000" # Uses: 24521
"\374\320" # Uses: 24726
"\001\000\000\000\000\000\0004" # Uses: 24481
"\001\000\000\000\000\000\000}" # Uses: 24384
"w\000\000\000\000\000\000\000" # Uses: 24347
"Q\000" # Uses: 24358
"\000\000" # Uses: 24776
"\377\377\377\377\377\377\377R" # Uses: 24407
"\035\000" # Uses: 24193
"\000\000\000\000\000\000\000\003" # Uses: 23719
"\375\377" # Uses: 23877
"\031\000\000\000\000\000\000\000" # Uses: 24139
"\376\376" # Uses: 24109
"\377\005" # Uses: 23932
"\377\377\377\377\377\377\377\222" # Uses: 23474
"\201\000\000\000" # Uses: 23821
"\377\377" # Uses: 23752
"\000\000\000\000\000\000\000\020" # Uses: 23608
"\001\000\000\000\000\000\000\003" # Uses: 23394
"\037\000\000\020" # Uses: 23396
"\360\375\000\000" # Uses: 23465
"\003\000\000\000\000\000\000\000" # Uses: 23254
"O\254" # Uses: 23115
"\000\000\000\000\000\000\264\273" # Uses: 22908
"\005\000\000\000\000\000\000\000" # Uses: 22986
"\377\377\376\376" # Uses: 23021
"\015\000\000\000\000\000\000\000" # Uses: 22203
"\020\000\000\000" # Uses: 21902
"!\000\000\020" # Uses: 21604
"\001\000\000\000" # Uses: 21642
"\001\000\000v" # Uses: 21464
"\000\000\000\000\000\000\000\316" # Uses: 21143
"\001\200" # Uses: 20681
"\014\000\000\000\000\000\000\000" # Uses: 20605
"\377\377\377\377\377\377\377\001" # Uses: 20155
"J\000\000\000\000\000\000\000" # Uses: 19454
"\000\000\000\036" # Uses: 19319
"\\\000\000\000\000\000\000\000" # Uses: 18836
"\006\000\000\000" # Uses: 18549
"\377x" # Uses: 18552
"\000\000\000\000\000\000\000\240" # Uses: 18221
"\004\000\000\000\000\000\000\000" # Uses: 18235
"\001\000\000\000\000\000\000\004" # Uses: 17647
"\001\252" # Uses: 4092
###### End of recommended dictionary. ######
Done 20862943 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.lTuoicM08g corpus/parse_name`
```

## parsed_certificate
command: cargo fuzz run -s none parsed_certificate /tmp/tmp.NZz9FSTJ5x corpus/parsed_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
#18238866	NEW    cov: 1323 ft: 3597 corp: 965/904Kb lim: 4096 exec/s: 161405 rss: 42Mb L: 2242/2242 MS: 1 PersAutoDict- DE: "\000\000"-
#19376831	DONE   cov: 1323 ft: 3597 corp: 965/904Kb lim: 4096 exec/s: 160139 rss: 42Mb
###### Recommended dictionary. ######
"U\035#" # Uses: 24122
"\377\377" # Uses: 24137
"U\035\036" # Uses: 24532
"U\035\021" # Uses: 24191
"\000\000\000\000\000\000\000\000" # Uses: 24068
"U\035%" # Uses: 24102
"U\035!" # Uses: 24136
"\001\000\000\030" # Uses: 23998
"U\035\017" # Uses: 24072
"\377\004" # Uses: 24380
"\000\000" # Uses: 24026
"i\006\000\000\000\000\000\000" # Uses: 23806
"*\203\010\214\233\033d}\005\001" # Uses: 23794
"\000\000\000\000" # Uses: 24017
"\377\236" # Uses: 23948
"+\006\001" # Uses: 23924
"\375\377\377\377" # Uses: 24109
"\002\000\000\000" # Uses: 24003
"U\035$" # Uses: 24169
"\001\000\000\035" # Uses: 23909
"U\0356" # Uses: 23945
"U\035\011" # Uses: 24005
"\001\314" # Uses: 23992
"U\035\037" # Uses: 23934
"U\035\023" # Uses: 24053
"\377\377\377\377" # Uses: 24047
"\003\000\000\200" # Uses: 23937
"\377\377\377\377\377\377\377\377" # Uses: 23907
"\377\377\377\377\377\377\377#" # Uses: 23879
"\377\377\377\377\377\377\377\016" # Uses: 24145
"(\000\000\000\000\000\000\000" # Uses: 23636
"+U\035" # Uses: 23712
"\200\000\000\002" # Uses: 24137
"\001\021" # Uses: 23700
"h\002\000\000" # Uses: 23637
"U\035 " # Uses: 23636
"\001\000\000\000\000\000\000\000" # Uses: 23399
"\377\377\377\026" # Uses: 23800
"\371\001\000\000\000\000\000\000" # Uses: 23564
"\005\006+" # Uses: 23710
"U\035\027" # Uses: 23618
"\002\000" # Uses: 23357
"\012\000\000\000\000\000\000\000" # Uses: 23145
"*\203\010\214\233\033d\207\005\001" # Uses: 23093
"\002\272" # Uses: 22996
"\200\377\377\377\377\377\377\370" # Uses: 23090
"\000\000\000\014" # Uses: 23035
"\017\000\000 " # Uses: 22765
"\377\377\377\377\377\377\377\222" # Uses: 22744
"TUUUUUU\001" # Uses: 22468
"\000\200" # Uses: 22639
"\001\000\000\000\000\000\000\004" # Uses: 22406
"\000\000\000\200" # Uses: 22448
"\377\011" # Uses: 22233
"\377\377\377\022" # Uses: 22235
"\001\000\000\000\000\000\000\001" # Uses: 22018
"\001\000\000\020" # Uses: 21981
"U\344\021" # Uses: 21756
"\201\000" # Uses: 21401
"\030\000\000\000\000\000\000\000" # Uses: 21761
"\013\000\000\000\000\000\000\000" # Uses: 21498
"q\001\000\000\000\000\000\000" # Uses: 21578
"\011\000\000\200" # Uses: 21330
"\000\000\000\374" # Uses: 21017
"\001\000\000\000" # Uses: 20668
"\177\000\000\000\000\000\000\000" # Uses: 19633
"\377\377\377\376" # Uses: 17816
"\000\005" # Uses: 16941
"\205\001\000\000\000\000\000\000" # Uses: 16186
"\200\000\000\000" # Uses: 14172
"\001\000\000\000\000\000\000\223" # Uses: 13566
"\001\000" # Uses: 13537
"\000\000\000\036" # Uses: 9522
"\000\000\375\320" # Uses: 8278
"\377\377\377\377\377\377\377\031" # Uses: 3568
###### End of recommended dictionary. ######
Done 19376831 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parsed_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parsed_certificate/ -max_total_time=120 /tmp/tmp.NZz9FSTJ5x corpus/parsed_certificate`
```

## path_builder
command: cargo fuzz run -s none path_builder /tmp/tmp.VRpDAoWwKP corpus/path_builder -- -max_total_time=120
exit: 0
seconds: 122
```
"\024\000" # Uses: 1274
"\377\377\377\377\377\377\377\001" # Uses: 1278
"\201\001\000\000\000\000\000\000" # Uses: 1221
"\177\000\000\006" # Uses: 1251
"\017\000" # Uses: 1237
"\377\377\377\377\377\377\377\025" # Uses: 1142
"y\000\000\000\000\000\000\000" # Uses: 1128
"+\006\001" # Uses: 1270
"\037\000\000\020" # Uses: 1145
"\011\000" # Uses: 1161
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 <)\024EQ\364\034\272\250n\353\3171J\001\235\270\006\340\034\246m\223\034\231,\207:X:qA" # Uses: 1161
"\001\000\000\000\000\000\000\004" # Uses: 1131
"\003\000" # Uses: 1169
"\001\000\000\016" # Uses: 1103
"\000\000\000\000\000\000\000\010" # Uses: 1178
"\320\215\037\262\271)\226s\357\014z\302\244\006\226\317\325\2141\333" # Uses: 1180
"\376\377\377\376" # Uses: 1112
"\000\000\000\000\000\000\003}" # Uses: 1147
"\377\377\377\177" # Uses: 1136
"\030\000\000\000\000\000\000\000" # Uses: 1065
"\371\377\377\377" # Uses: 1174
"+\000\000\000" # Uses: 1146
"0\015\006\011+\206H\206\367\015\001\001\013\005\000" # Uses: 1139
"'\000" # Uses: 1086
"1\0150\013\006\003U\004\003\014\004root" # Uses: 1131
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \3763\345z\234\217p\037\345\200w\377\254]\012\335\235\215\271\203q\235\011\322\347\341\217\342\210'\267\371" # Uses: 1050
"\377\013" # Uses: 1039
"\001\000\000\000\0000\352\260" # Uses: 1005
"\001kI\037\324\300!\200\250\217\335\227\273*~\334\363\332\375\341" # Uses: 993
"\373\377\377\377" # Uses: 1003
"\000\000\000\000\000\000\000\030" # Uses: 962
"0\202\003x0\202\002`\240\003\002\001\002\002\024R|\031P9\3068\016\024\237\262\027\270\201\367\317\370f\321\2260\015\006\011*\206H\206\367\015\001\001\013\005\0000\0171\0150\013\006\003U\004\003\014\004R" # Uses: 947
"\001\000" # Uses: 1060
"\024\000\000\000\000\000\000\000" # Uses: 955
"0\202\001\"0\015\006\011*\206H\206\367\015\001\001\001\005\000\003\202\001\017\0000\202\001\012\002\202\001\001\000\307\004\031\310\262\374(w\345\231\216\360\005\213\015[\3458\001\360\360\360\360\360\360\360\275\310\303,\363" # Uses: 934
"\377\025" # Uses: 909
"\377\377\377\013" # Uses: 860
"\377\377\377\014" # Uses: 916
"\026\000\000\000\000\000\000\000" # Uses: 910
"\016\000" # Uses: 798
"\000\000\000\374" # Uses: 824
"\000\005" # Uses: 825
"\001\000\000\000\000\000\000 " # Uses: 876
"\005\000\000\000" # Uses: 811
"\001\000\000\000\000\000\000\024" # Uses: 843
"\007\000" # Uses: 809
"\001\200" # Uses: 741
"\036\000\000\200" # Uses: 768
"\377\377\377\377\377\377\377\016" # Uses: 758
"0\015\006\006\253\206H\206\367\377\001\001\013\005\000" # Uses: 775
"\000\020" # Uses: 741
")\000\000\000" # Uses: 718
"0\202\003x0\202\002`\240\003\002\001\002\002\024R|\031P9\3068\016\024\237\262\027\270\201\367\317\370f\321\2220\015\006\011*\206H\206\367\015\001\001\013\005\0000\0171\0150\013\006\003U\004\003\014\004R" # Uses: 679
"\377\377\377\377\377\377\000\200" # Uses: 659
"~\003\000\000\000\000\000\000" # Uses: 662
"\000\000\000\004" # Uses: 624
"\000\000\000\027" # Uses: 601
"\000\002" # Uses: 498
"1\0170\015\006\003U\004\003\014\006targ" # Uses: 494
"0\015\006\011*\206H\206\367\015\177\000\000\006\000" # Uses: 443
"\000\024" # Uses: 429
"1\0150\013\006\003U\004\003\014\004ro\342t" # Uses: 341
"0\015\006\011*\206H\013\001\001\206\367\015\005\000" # Uses: 295
"\306\005\000\000\000\000\000\000" # Uses: 337
"\377\377\377\377\377\377\377\022" # Uses: 303
"\035\000" # Uses: 296
"\015\000\000\000" # Uses: 259
"\377\177" # Uses: 243
"\011\000\000\000\000\000\000\000" # Uses: 266
"0\015\006\011*\206H\206\367\015\001\001\014\005\000" # Uses: 232
"\001\000\000\000\000\000\000\006" # Uses: 247
"!\000\000\020" # Uses: 251
"\200\000" # Uses: 145
"0\015\006\011*\206H\206\367\015\001\001\015\005\000" # Uses: 104
"\377\377\377\377\377\377\377\012" # Uses: 104
"\377\377\377\364" # Uses: 64
";\000\000\000\000\000\000\000" # Uses: 48
"\244\377\377\377" # Uses: 34
###### End of recommended dictionary. ######
Done 2750582 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/path_builder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/path_builder/ -max_total_time=120 /tmp/tmp.VRpDAoWwKP corpus/path_builder`
```

## quic_frames
command: cargo fuzz run -s none quic_frames /tmp/tmp.AxNFwnrVJW corpus/quic_frames -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\3776" # Uses: 1734
"\001\000\000\001" # Uses: 1766
"y\000\000\000" # Uses: 1751
"\026\001\000\000\000\000\000\000" # Uses: 1642
"\377\377\377\003" # Uses: 1811
"\001." # Uses: 1686
"\000\000\000\000\000\000\000\035" # Uses: 1597
"\377\377\377\377\000\000\000\000" # Uses: 1637
"\011\000\000\000\000\000\000\000" # Uses: 1541
"\000\031" # Uses: 1646
"\001\007" # Uses: 1624
"\013\000\000\000\000\000\000\000" # Uses: 1490
"\016\001\000\000" # Uses: 1539
"3\000" # Uses: 1478
"\000\000\000\014" # Uses: 1550
"\007\000\000\000" # Uses: 1478
"\022\000" # Uses: 1595
"\006\377\377\377\377\377\377\377" # Uses: 1494
"\001\001" # Uses: 1556
"\005\000" # Uses: 1521
"\377\377(\271\004\203\364\323" # Uses: 1498
"!\000\000\000\000\000\000\000" # Uses: 1470
"\036\377\377\377\377\377\377\377" # Uses: 1366
"A\000\000\000\000\000\000\000" # Uses: 1483
".\000\000\000" # Uses: 1490
"\001\026" # Uses: 1527
"\377?" # Uses: 1489
"\377\004" # Uses: 1420
"\377\007" # Uses: 1430
"\001\000\000\0007\224\376/" # Uses: 1431
"\025\000" # Uses: 1377
"\376\001\000\000\000\000\000\000" # Uses: 1369
"\377\013" # Uses: 1412
"\377\377\377\377\377\377\377\031" # Uses: 1387
"\001\000\000\004" # Uses: 1430
"\000\000\000\000\000\000\000\024" # Uses: 1335
"\000\000\000\000\000\000\001\022" # Uses: 1216
"\377\377\377\377\377\377\377!" # Uses: 1195
"\001\000\000\000\000\010+\020" # Uses: 1232
"\001\037" # Uses: 1231
"\000\000\000\000\000\000\000 " # Uses: 1305
"\001\013" # Uses: 1234
"\377\002" # Uses: 1290
"O\000" # Uses: 1180
"\000\000\000\000\000\000\000\005" # Uses: 1123
"\301\000\000\000\000\000\000\000" # Uses: 1148
"\001\000\000\000\000\000\000\021" # Uses: 1103
"\377\377\377\377\377\377\377d" # Uses: 1122
"\215\000\000\000\000\000\000\000" # Uses: 1064
"l\000" # Uses: 1110
"\034\000\000\000\000\000\000\000" # Uses: 1041
":\000\000\000\000\000\000\000" # Uses: 985
"\001T" # Uses: 939
"\377y" # Uses: 852
"4\000" # Uses: 807
"c\001\000\000\000\000\000\000" # Uses: 769
"\000\015" # Uses: 643
"\001\000\000\000\000\005zt" # Uses: 668
"\006UUUUUUU" # Uses: 665
"\243\003\000\000\000\000\000\000" # Uses: 652
"g\000" # Uses: 585
":\000\000\000" # Uses: 533
"\267\001\000\000\000\000\000\000" # Uses: 539
"c\012\000\000\000\000\000\000" # Uses: 515
"\001\012" # Uses: 461
"\377\377\377\377\377\377\377^" # Uses: 466
"\000\025" # Uses: 435
"\262\007\000\000\000\000\000\000" # Uses: 392
"\001\000\000\000\000\000\000\032" # Uses: 390
"\000\000\000\000\000\000\000@" # Uses: 388
"\377\017" # Uses: 394
"\000\013" # Uses: 356
"\001\000\000\000\000\000\000\214" # Uses: 301
"\001\000\000\023" # Uses: 285
"\002\000" # Uses: 291
"~\000\000\000\000\000\000\000" # Uses: 250
"\377?\000\000" # Uses: 94
"\377\377\377\004" # Uses: 34
###### End of recommended dictionary. ######
Done 5327092 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/quic_frames -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/quic_frames/ -max_total_time=120 /tmp/tmp.AxNFwnrVJW corpus/quic_frames`
```

## quic_packets
command: cargo fuzz run -s none quic_packets /tmp/tmp.z8Or8zcSdx corpus/quic_packets -- -max_total_time=120
exit: 0
seconds: 122
```
"\203\224\000\000\000\000\000\000" # Uses: 1157
"\223\224\310Q\360>W\010" # Uses: 1156
"\377-" # Uses: 1228
"\006\000" # Uses: 1217
"\223\224\310Q\360>S\010" # Uses: 1169
"\376\377\377\377" # Uses: 1164
"ibb\300" # Uses: 1159
"iiT\000\017\000\037@" # Uses: 1158
"\377\377\377\377\377\377\3776" # Uses: 1134
"\203\224\310\360>A\032Q" # Uses: 1140
"\000\006\000\005" # Uses: 1147
"CCCCCCCC" # Uses: 1110
"\327\327\327\327\327\327\327\327" # Uses: 1193
"\203\224\310\360>QWr" # Uses: 1089
"WA\000\032\001\000\000\000" # Uses: 1095
"\223\224\000\000\000\000\000\000" # Uses: 1040
"A\003\003\003\013\003\003\003" # Uses: 1142
"\002\003\001@" # Uses: 1121
"\001\003\003\003\013\007\003\003" # Uses: 1065
"EDDD" # Uses: 1047
"\223\224\310Q\020\301\250\376" # Uses: 1041
"\012\252\252\252\252\252\252\252" # Uses: 1040
"\016\000\000\000" # Uses: 1054
"\024\000\000\000\000\000\000\000" # Uses: 1051
"\377\377\377\377\377\377\377\310" # Uses: 994
"\203\224\310\003\360>?\000" # Uses: 987
"\251\252\252\252" # Uses: 985
"\347\360Q>\310\010W\224" # Uses: 959
"\001\210" # Uses: 986
"\000\000\000\000\000\000\000\037" # Uses: 927
"BA\342!\257D\206\000" # Uses: 863
"\360>\310W\010\000\032\001" # Uses: 788
"\203\224\310\360>Q:W" # Uses: 887
"\361\023%=\217\251\312\210" # Uses: 878
"\001\000\000\000\000\000\000y" # Uses: 841
"\217.o\365\200\002u\361" # Uses: 815
"d~x\277\347\006\312L" # Uses: 757
"\203\224\310\360>QW\001" # Uses: 831
"Ib:\265" # Uses: 773
"P046" # Uses: 761
"\224bb\301" # Uses: 743
"\031\000\000\000\000\000\000\000" # Uses: 750
"\001\000\000\000\000\000\000\024" # Uses: 698
"\223\224\310Q\360;W\010" # Uses: 747
"\005\000" # Uses: 663
"\001\000\000\003" # Uses: 721
"\010\000\032\033\033\033\033\002" # Uses: 620
"\376\000\000\000\000\000\000\000" # Uses: 632
"\212\213\213\213" # Uses: 665
"i\267\305F" # Uses: 614
"\337\327KV>Qs." # Uses: 594
"\377\377\001\210" # Uses: 565
"\371\022\003\366" # Uses: 589
"\376\347\001\002" # Uses: 575
"\325\000\000\000" # Uses: 550
".\000\000\000" # Uses: 522
"\203\224\310\360>QW\017" # Uses: 524
"z9A\000" # Uses: 531
"KKKKKKKK" # Uses: 481
"\207\002" # Uses: 400
"\312\010=F" # Uses: 387
"\203\224\310\360>QW\226" # Uses: 413
"\377\377\377\016" # Uses: 361
"\203\224\310\360>QW\003" # Uses: 367
"\374\\\240iH\020\237#" # Uses: 356
":\000\000\000\000\000\000\000" # Uses: 310
"\377\377\377\377\377\377\377'" # Uses: 298
"\377\377\377\003" # Uses: 288
"\000\000\000\000\000\000\000\006" # Uses: 246
"\377\377\377\013" # Uses: 213
"\377\377\001\220" # Uses: 168
"\377\377\377\377\377\377\377\374" # Uses: 156
"\032\373\204\004" # Uses: 131
"\010\000\000\000" # Uses: 108
"\000\002\000\000" # Uses: 101
"\221\224\310Q\360>W\010" # Uses: 49
"\377\377\377\377\377\377\377\276" # Uses: 16
"q\000\000\000" # Uses: 9
###### End of recommended dictionary. ######
Done 7548473 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/quic_packets -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/quic_packets/ -max_total_time=120 /tmp/tmp.z8Or8zcSdx corpus/quic_packets`
```

## sct_list
command: cargo fuzz run -s none sct_list /tmp/tmp.3z8Ynzre62 corpus/sct_list -- -max_total_time=120
exit: 0
seconds: 121
```
"\222\000\000\000\000\000\000\000" # Uses: 2098
"\000\000\000\311" # Uses: 2045
"\377\377\377\347" # Uses: 2010
"\372\002\000\000\000\000\000\000" # Uses: 2016
"\010\000\000\000\000\000\000\000" # Uses: 2039
"\001\000\000\000\000\000\000N" # Uses: 2003
"\005\000\000\000\000\000\000\000" # Uses: 1832
"Ynl3\206\224\262Yr\242V\310\240\350\335\220Jv\350\010=\332\207;\001\0108(\024<\356Y" # Uses: 1872
"\001\000\000>" # Uses: 1902
"\000\000\000\000\000\000\012\251" # Uses: 1908
":\001" # Uses: 1893
"\011\000\000\000\000\000\000\000" # Uses: 1882
"\000\000\000\200" # Uses: 1902
"\236\013\000\000\000\000\000\000" # Uses: 1796
"\177\000\000\000" # Uses: 1742
"\226\001\000\000\000\000\000\000" # Uses: 1705
"\001\000\000\000\000\000\003p" # Uses: 1783
"\034\000\000\000\000\000\000\000" # Uses: 1734
"h\001\000\000" # Uses: 1652
"\021\002\000\000" # Uses: 1702
"\237\000\000\003" # Uses: 1613
"Q\000\000\000\000\000\000\000" # Uses: 1637
"\375\377\377\377" # Uses: 1596
"\377\377\377)" # Uses: 1510
"=\000" # Uses: 1461
"?\000" # Uses: 1433
"\000\000\000\000\000\000\000\007" # Uses: 1442
"\000\000\000\366" # Uses: 1302
"\000\000\000\000\000\000\003\016" # Uses: 1401
"\377\377\377\377\377\377\007$" # Uses: 1275
"\006\377\377\377\377\377\377\377" # Uses: 1293
"f\001" # Uses: 1397
"\205\000\000\000\000\000\000\000" # Uses: 1289
"p\003\000\000\000\000\000\000" # Uses: 1241
"\001UUUUUUU" # Uses: 1269
"\377\377\377\377\377\377\377\000" # Uses: 1215
"\212\012\000\000\000\000\000\000" # Uses: 1166
"\377\377\377\377\377\377\004\344" # Uses: 1183
"\021\000\000 " # Uses: 1093
"\376\377\377\370" # Uses: 1146
"\301\000\000\021" # Uses: 1121
"\215\012\000\000\000\000\000\000" # Uses: 1118
"\377\377\377\377\377\377\377\026" # Uses: 1037
"\377\200" # Uses: 1050
"\007\000\000\000\000\000\000\000" # Uses: 1047
"\000\000\000\201" # Uses: 924
".\326\244M\353\217\014\206Fgv\234N\335\004\037\204#gU\372:\254\2464\320\223]\374\325\232p" # Uses: 864
"\033\000\000\000\000\000\000\000" # Uses: 857
"\003\200*\302b\366\340^\003\370\274o{\230Q2O\327j=\365\267YQu\342\"\373\216\233\325\366" # Uses: 915
"\212\004\000\000\000\000\000\000" # Uses: 884
"\001\000\000!" # Uses: 792
"\010\000\000\000" # Uses: 775
"\001\021" # Uses: 768
"\307\015\000\000\000\000\000\000" # Uses: 671
"\217\007\000\000\000\000\000\000" # Uses: 593
"\310\377\377\377" # Uses: 576
"T\001\000\000\000\000\000\000" # Uses: 513
"\037V\321\253\224pJA\335?\352\375\364i\223U0,\0241\277\346\023F\010\237\377\256y]\314/" # Uses: 478
"\001\000\000\004" # Uses: 516
"\355\332\353\201\\c!4I\264{\345\007y\005\253\320\3311G\302z\305\024k;\305\216C\351\266\307" # Uses: 481
"\001\000\000\000\000\000\001\342" # Uses: 532
"\217\227-\351\317S\331\352\241d1\330\352\365\213Xf|\375\014\254O\2274T\261\231iQ\357\225\207" # Uses: 480
"\323\002\000\000\000\000\000\000" # Uses: 474
"\377\377\377\377\377\377\002]" # Uses: 444
"\001\027" # Uses: 405
"\377\377\377\377\377\377\007\300" # Uses: 349
"F\257\206=;>\345\237\245w\336\250$]6\260\331\355\"\242#\364awA\"\224R\356\225P_" # Uses: 348
"\3021~WE\031\243E\356\1778\336\262\220A\353\307\302!Z\"\277\177\325\265\255v\232\331\016R\315" # Uses: 363
"\370\377\377\377" # Uses: 333
" \000\000\000\000\000\000\000" # Uses: 325
"\177\000" # Uses: 241
"\001\000\000\000\000\000\000\032" # Uses: 235
"\247\011\000\000\000\000\000\000" # Uses: 220
"\000>" # Uses: 135
"\377\377\377\011" # Uses: 124
"\001\000\000\000\000\000\003]" # Uses: 122
"\300\000\000\032" # Uses: 106
"\377\377\377\020" # Uses: 105
###### End of recommended dictionary. ######
Done 4213075 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/sct_list -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/sct_list/ -max_total_time=120 /tmp/tmp.3z8Ynzre62 corpus/sct_list`
```

