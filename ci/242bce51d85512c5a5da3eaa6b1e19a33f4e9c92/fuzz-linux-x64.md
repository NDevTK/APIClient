# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 242bce51d85512c5a5da3eaa6b1e19a33f4e9c92
run: https://github.com/NDevTK/APIClient/actions/runs/50952499025 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 17
```
  Downloaded toml_datetime v1.1.1+spec-1.1.0
  Downloaded toml_parser v1.1.2+spec-1.1.0
  Downloaded strsim v0.11.1
  Downloaded crossbeam-deque v0.8.6
  Downloaded crossbeam-utils v0.8.21
  Downloaded semver v1.0.28
  Downloaded getrandom v0.4.2
  Downloaded serde_derive v1.0.228
  Downloaded proc-macro2 v1.0.106
  Downloaded unicode-ident v1.0.24
  Downloaded serde v1.0.228
  Downloaded memchr v2.8.0
  Downloaded indexmap v2.14.0
  Downloaded serde_json v1.0.150
  Downloaded rayon v1.12.0
  Downloaded winnow v1.0.3
  Downloaded syn v2.0.117
  Downloaded rustix v1.1.4
  Downloaded libc v0.2.186
  Downloaded linux-raw-sys v0.12.1
  Downloaded utf8parse v0.2.2
   Compiling serde_core v1.0.228
   Compiling proc-macro2 v1.0.106
   Compiling quote v1.0.45
   Compiling unicode-ident v1.0.24
   Compiling crossbeam-utils v0.8.21
   Compiling libc v0.2.186
   Compiling utf8parse v0.2.2
   Compiling zmij v1.0.21
   Compiling syn v2.0.117
   Compiling crossbeam-epoch v0.9.18
   Compiling anstyle-parse v1.0.0
   Compiling rayon-core v1.13.0
   Compiling serde_json v1.0.150
   Compiling camino v1.2.2
   Compiling anstyle-query v1.1.5
   Compiling thiserror v2.0.18
   Compiling serde v1.0.228
   Compiling anstyle v1.0.14
   Compiling getrandom v0.4.2
   Compiling colorchoice v1.0.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling rustix v1.1.4
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling heck v0.5.0
   Compiling bitflags v2.11.1
   Compiling current_platform v0.2.0
   Compiling clap_lex v1.1.0
   Compiling anyhow v1.0.102
   Compiling winnow v1.0.3
   Compiling itoa v1.0.18
   Compiling memchr v2.8.0
   Compiling strsim v0.11.1
   Compiling cfg-if v1.0.4
   Compiling linux-raw-sys v0.12.1
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling clap_builder v4.6.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling once_cell v1.21.4
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling rayon v1.12.0
   Compiling tempfile v3.27.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 16.22s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.zWvxvG0uKa corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 201
```
"\377\021" # Uses: 252
"u\000\000\000\000\000\000\000" # Uses: 292
"\001\000\000\001" # Uses: 267
"\203\000\000\000\000\000\000\000" # Uses: 253
"\001\000\000\000\000\000\000\020" # Uses: 271
"\001\000\000\000\000\000\000\022" # Uses: 224
"\000\000\000\000\000\000\0001" # Uses: 223
"\376\377\377\000\000\000\000\000" # Uses: 265
"\377\377\377\377\377\005F<" # Uses: 278
"\377\377\377\001" # Uses: 282
"\010\000\000\000\000\000\000\000" # Uses: 236
"\377\377\377\377\377\377\000\213" # Uses: 249
"\015\014\000\000\000\000\000\000" # Uses: 250
"j1\001\000\000\000\000\000" # Uses: 265
"\001\000\000\004" # Uses: 242
"\001\000\000\013" # Uses: 254
"7\000\000\000" # Uses: 220
"\362\377\377\377\377\377\377\377" # Uses: 232
"\000\001\000\000" # Uses: 234
"k\\\005\000\000\000\000\000" # Uses: 222
"\001\000\000\000\000\000\000d" # Uses: 228
"7\004\000\000\000\000\000\000" # Uses: 204
"\001\006" # Uses: 230
"\003\000\000\000\000\000\000\000" # Uses: 216
"\001\004" # Uses: 222
"3\000\000\000\000\000\000\000" # Uses: 191
"\377\377\377\004" # Uses: 220
"\341\377\377\377\377\377\377\377" # Uses: 202
"v\000\000\000\000\000\000\000" # Uses: 187
"\001\022" # Uses: 202
"\377\377\377\377\377\376\377\221" # Uses: 203
"\313\002\000\000\000\000\000\000" # Uses: 191
"\377\007\000\000" # Uses: 190
"\000\000\000\000\000\000\0000" # Uses: 207
"\320\002" # Uses: 202
"\377\377\377\377\377\377\377\016" # Uses: 212
"\015\000\000\000\000\000\000\000" # Uses: 198
"l\001\000\000" # Uses: 188
"P\377\377\000\000\000\000\000" # Uses: 194
"\014\014\000\000\000\000\000\000" # Uses: 190
"\001\036" # Uses: 174
"\000\000\000\000\000\000\001\273" # Uses: 180
"\000\000\000\014" # Uses: 196
"\377\377" # Uses: 199
"\020\000" # Uses: 184
"\377\003" # Uses: 166
"\001\000\000\000\000\000\000\001" # Uses: 172
"\000\000\000\000\000\000\000\020" # Uses: 174
"\011\000" # Uses: 148
"\351\000\000\000" # Uses: 147
"v\000" # Uses: 152
"\376\377\377\377\377\377\377\017" # Uses: 121
"\000\000\000\000\000\000\014\014" # Uses: 130
"\001\000" # Uses: 132
"\001\017" # Uses: 101
"\000\226\226\227" # Uses: 99
"\001\000\000\000\000\000\014\014" # Uses: 107
"\001\000\000\000\177\377\377\377" # Uses: 100
"\377\377\377\377\377\377\377\006" # Uses: 94
"\000\000\000\000\000\002\373\314" # Uses: 101
"S\000\000\000\000\000\000\000" # Uses: 90
"Pm\027\000" # Uses: 103
"\377\377\377\021" # Uses: 67
"\377\010" # Uses: 80
"\207\002\000\000\000\000\000\000" # Uses: 70
"\000\000\001\274" # Uses: 67
"\000\004\000\000" # Uses: 89
"Y\000\000\000" # Uses: 83
"\036\006\000\000\000\000\000\000" # Uses: 58
"\001\000\000\206" # Uses: 65
"\377\377\377\377\377\377\377\001" # Uses: 38
"H\015\000\000\000\000\000\000" # Uses: 56
"\001\000\000\000\000\000\000\011" # Uses: 31
"/\020\000\000\000\000\000\000" # Uses: 26
"\024\000" # Uses: 23
"\354\377\377\377\377\377\377\377" # Uses: 6
"\000\001" # Uses: 10
"\000\000\004\000" # Uses: 5
###### End of recommended dictionary. ######
Done 470739 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.zWvxvG0uKa corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.isZazq1nXD corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 121
```
"1\"\001\000" # Uses: 2501
"\023\000\000\000" # Uses: 2497
"\000\020" # Uses: 2515
"\371\377\377\377\377\377\377\177" # Uses: 2532
"TUUUUUU\001" # Uses: 2410
"1\0250\023\006\003U\004\003\014\014interm" # Uses: 2572
"\011\000\000\200" # Uses: 2538
"\325\377\377\377" # Uses: 2533
"\323\007\000\000\000\000\000\000" # Uses: 2477
"\000\000\000\022" # Uses: 2346
"\022\000\000\000" # Uses: 2427
"'\000" # Uses: 2430
"\025\000\000\000" # Uses: 2336
"\367\377\377\377" # Uses: 2315
"\033\000\000\000" # Uses: 2412
"\026\000" # Uses: 2347
"\377\377\377\377\377\377\377\000" # Uses: 2250
"\376\377\377\374" # Uses: 2254
"\021\000\000\000" # Uses: 2222
"\011\000" # Uses: 2161
"+\000" # Uses: 2233
"|\003\000\000" # Uses: 2240
"\377\377\377\377\377\010!\007" # Uses: 2092
"\025\000" # Uses: 2088
"\000\200" # Uses: 2106
"\326\377\377\377" # Uses: 2082
"\332\000\000\000\000\000\000\000" # Uses: 2065
"\032\000" # Uses: 1932
"U\0357" # Uses: 1854
"\000\023" # Uses: 1894
"\001\015" # Uses: 1945
"\021\000\000 " # Uses: 1815
"\005\000" # Uses: 1832
"0\015\006\011*\206H\206\367Z\001\001\013\005\017" # Uses: 1898
"~\377\377\377\377\377\377\377" # Uses: 1775
"\001\000\000\000\000\000\003\240" # Uses: 1738
"&\000\000\000" # Uses: 1820
"\376\377\377\377\377\377\377\177" # Uses: 1837
"\001\000\000\000\000\000\000\004" # Uses: 1759
"\011\000\000\000" # Uses: 1746
"\377\377\377\377\377\377\377\011" # Uses: 1786
"\376\377\377\376" # Uses: 1746
"\010\000\000\000\000\000\000\000" # Uses: 1732
"\000\000\000\000" # Uses: 1682
"0\015\006\011*\206H\206\367Z\001\001\013\005\000" # Uses: 1623
"\001\000\000\000\000\000\000\020" # Uses: 1633
"\001\000\000\000\000\000\000\013" # Uses: 1608
"\003\000\000\240" # Uses: 1589
"\301\000\000\031" # Uses: 1583
"\007\000\000\000\000\000\000\000" # Uses: 1524
"0\015\006\011*\206H\206\367\014\376\001\013\005\000" # Uses: 1438
"\037\000\000\020" # Uses: 1463
"\000\000\000\015" # Uses: 1504
"\377\011" # Uses: 1366
"\000\000\002\210" # Uses: 1440
"\237\003\000\000\000\000\000\000" # Uses: 1348
"\377\377\377\377\377\002T\020" # Uses: 1368
"2\000\000\000\000\000\000\000" # Uses: 1242
"\013\000" # Uses: 1195
"U\344\016" # Uses: 1128
"\012\000\023" # Uses: 1130
"1\0170\015\006\003U\004\003\014\006targ" # Uses: 1099
"\377\377\377\016" # Uses: 1022
"\006\000\000@" # Uses: 923
"\000\015" # Uses: 872
"\001\020" # Uses: 899
"\000\000\000\000\000\000\000\034" # Uses: 833
"\257\233:p\206E\010\255\002\315\374\375F`\202}Fc1\333" # Uses: 762
"\200\377\377\377\377\377\377\371" # Uses: 600
"\376\377\377\326" # Uses: 552
"\001\000\000\000\000\000\000\006" # Uses: 519
"0\015\003\011*\206H\206\367\015\001\001\013\005\000" # Uses: 491
"\377\377\377&" # Uses: 461
"\015\000\000\000\000\000\000\000" # Uses: 299
"\377\377\377\001" # Uses: 220
"*\000" # Uses: 160
"\177\000" # Uses: 148
"\376\377\377\377\377\377\377\377" # Uses: 20
###### End of recommended dictionary. ######
Done 4873515 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.isZazq1nXD corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.6TXNDFH5vA corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#45793875	REDUCE cov: 452 ft: 884 corp: 236/9410b lim: 4096 exec/s: 587100 rss: 43Mb L: 95/133 MS: 1 EraseBytes-
#47813779	REDUCE cov: 452 ft: 884 corp: 236/9408b lim: 4096 exec/s: 590293 rss: 43Mb L: 22/133 MS: 4 EraseBytes-ChangeBinInt-CopyPart-ShuffleBytes-
#47856467	REDUCE cov: 452 ft: 884 corp: 236/9406b lim: 4096 exec/s: 590820 rss: 43Mb L: 20/133 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: "\371\377\377\377\377\377\377\177"-
#47960927	REDUCE cov: 452 ft: 884 corp: 236/9405b lim: 4096 exec/s: 584889 rss: 43Mb L: 70/133 MS: 5 ChangeASCIIInt-ChangeBit-EraseBytes-PersAutoDict-CMP- DE: "0\003"-"\001\000\000\000\000\000\000\026"-
#48327081	REDUCE cov: 452 ft: 884 corp: 236/9403b lim: 4096 exec/s: 589354 rss: 43Mb L: 7/133 MS: 4 PersAutoDict-EraseBytes-ShuffleBytes-EraseBytes- DE: "\004\000\000\000"-
#48549014	REDUCE cov: 452 ft: 884 corp: 236/9402b lim: 4096 exec/s: 584927 rss: 43Mb L: 19/133 MS: 3 ChangeASCIIInt-CopyPart-EraseBytes-
#48645390	REDUCE cov: 452 ft: 884 corp: 236/9400b lim: 4096 exec/s: 586089 rss: 43Mb L: 17/133 MS: 1 EraseBytes-
#48694366	REDUCE cov: 452 ft: 884 corp: 236/9398b lim: 4096 exec/s: 586679 rss: 43Mb L: 15/133 MS: 1 EraseBytes-
#49816808	REDUCE cov: 452 ft: 884 corp: 236/9397b lim: 4096 exec/s: 586080 rss: 43Mb L: 6/133 MS: 2 ChangeBit-EraseBytes-
#50405160	REDUCE cov: 452 ft: 884 corp: 236/9393b lim: 4096 exec/s: 586106 rss: 43Mb L: 10/133 MS: 2 EraseBytes-ChangeBinInt-
#58712326	REDUCE cov: 452 ft: 885 corp: 237/9488b lim: 4096 exec/s: 587123 rss: 43Mb L: 95/133 MS: 1 CrossOver-
#60553651	REDUCE cov: 452 ft: 885 corp: 237/9484b lim: 4096 exec/s: 587899 rss: 43Mb L: 66/133 MS: 5 CrossOver-CrossOver-ChangeBit-ChangeByte-EraseBytes-
#62169729	REDUCE cov: 452 ft: 887 corp: 238/9622b lim: 4096 exec/s: 586506 rss: 43Mb L: 138/138 MS: 3 CrossOver-ChangeBinInt-CopyPart-
#62274635	REDUCE cov: 452 ft: 887 corp: 238/9579b lim: 4096 exec/s: 587496 rss: 43Mb L: 95/133 MS: 1 EraseBytes-
#63946049	REDUCE cov: 452 ft: 887 corp: 238/9578b lim: 4096 exec/s: 586661 rss: 43Mb L: 6/133 MS: 4 CopyPart-ChangeByte-PersAutoDict-EraseBytes- DE: "0\003"-
#67108864	pulse  cov: 452 ft: 887 corp: 238/9578b lim: 4096 exec/s: 588674 rss: 43Mb
#69322667	REDUCE cov: 452 ft: 887 corp: 238/9574b lim: 4096 exec/s: 587480 rss: 43Mb L: 11/133 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\000"-
#70635894	REDUCE cov: 452 ft: 887 corp: 238/9571b lim: 4096 exec/s: 588632 rss: 43Mb L: 11/133 MS: 2 EraseBytes-ChangeBinInt-
#70774869	DONE   cov: 452 ft: 887 corp: 238/9571b lim: 4096 exec/s: 584916 rss: 43Mb
###### Recommended dictionary. ######
"\020\000" # Uses: 112791
"\025\000\000\000\000\000\000\000" # Uses: 107372
"\024\000" # Uses: 112901
"\000\000\000\025" # Uses: 112140
"\020\000\000\000\000\000\000\000" # Uses: 106766
"\003\000\000\000\000\000\000\000" # Uses: 106837
"\000\000\000\000\000\000\000\000" # Uses: 107384
"\377\377\377\377\377\377\377\377" # Uses: 106474
"\037\000\000\020" # Uses: 112058
"\377\377\377\377\377\377\377\007" # Uses: 107245
"\001\000\000\000" # Uses: 112276
"*\003" # Uses: 112575
"\001\000\000\000\000\000\000\000" # Uses: 106691
"\377\377\377\377\377\377\377\\" # Uses: 106971
"\377\377\377\377\377\377\377." # Uses: 106518
"\016D" # Uses: 112947
"\004\000\000\000" # Uses: 112003
"\035\000\000\000\000\000\000\000" # Uses: 107068
"\200\000\000\001" # Uses: 112429
"\200\000\000\005" # Uses: 112296
";\000\000\000\000\000\000\000" # Uses: 107366
"*\004" # Uses: 113253
"\013\000\000\000" # Uses: 112655
"+\004" # Uses: 112289
"\037\000\000\007" # Uses: 112252
"\000\000" # Uses: 112954
"\377\377\377\377\377\377\377\011" # Uses: 106616
"(\000\000\000\000\000\000\000" # Uses: 106824
"\001\000\000\016" # Uses: 112007
"\000\000\000\000" # Uses: 111857
"\377\377\377\377" # Uses: 111833
"Q\000\000\000\000\000\000\000" # Uses: 107028
"\371\377\377\377\377\377\377\177" # Uses: 106748
"\005\000\000\000\000\000\000\000" # Uses: 107301
"\010\000" # Uses: 112930
"\001\000\000\200" # Uses: 112006
"\000\000\000\002" # Uses: 112344
"\201\000\000\025" # Uses: 112282
"\021\000\000 " # Uses: 111688
"0\003" # Uses: 112646
"\001\002" # Uses: 112269
"\021\000\000\000\000\000\000\000" # Uses: 106638
"\016\004" # Uses: 111830
"j\003" # Uses: 111729
"\014\000" # Uses: 111953
":\001" # Uses: 112044
"\177\000\000\000\000\000\000\000" # Uses: 102469
"\001\006" # Uses: 106390
"\000\200" # Uses: 101995
"\001\000\000\006" # Uses: 102075
"\000\002" # Uses: 100591
"\373\377\377\377" # Uses: 89492
"\023\000\000@" # Uses: 89433
")0" # Uses: 89119
"\006\000" # Uses: 77162
"\377\377\377\011" # Uses: 49943
"\"\004" # Uses: 46046
"\001\000\000\000\000\000\000\026" # Uses: 32625
###### End of recommended dictionary. ######
Done 70774869 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.6TXNDFH5vA corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.uvgAgunF1T corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\237" # Uses: 4835
"$\000\000\000\000\000\000\000" # Uses: 4824
"\377\377\377\001" # Uses: 4892
"\200\000\000\000\000\000\000\000" # Uses: 4850
"\001\000\001\312" # Uses: 4925
"J\000\000\000\000\000\000\000" # Uses: 4862
"]\035\034" # Uses: 4809
"1\0350\033\006\003U\004C\014\024test intermediate ca" # Uses: 4708
"\000\000\000\000\000\000\000\004" # Uses: 4827
"U\035%" # Uses: 4783
"\377\020" # Uses: 4918
"\000\000\000\000\000\000\000\002" # Uses: 4749
"\362\000\000\000\000\000\000\000" # Uses: 4643
"e\000\000\000\000\000\000\000" # Uses: 4733
"\004\000\000\000\000\000\000\000" # Uses: 4650
"\003\000\000\200" # Uses: 4721
"\335\001\000\000\000\000\000\000" # Uses: 4556
"\005\000\000\000" # Uses: 4618
"\000\013" # Uses: 4541
"1\0350\033\006\003U\004\003\014\024teste tirmnediate ca" # Uses: 4520
"\016\000\000\000\000\000\000\000" # Uses: 4492
"\377\377\000\334" # Uses: 4520
"\000\376" # Uses: 4449
"3\000\000\000\000\000\000\000" # Uses: 4436
"\377\013" # Uses: 4476
"*\000\000\000\000\000\000\000" # Uses: 4294
"\356\377\377\377" # Uses: 4399
"\037\002\000\000\000\000\000\000" # Uses: 4364
"\377\377\377\024" # Uses: 4377
"t\000\000\000\000\000\000\000" # Uses: 4317
"\251\252\252\252\252\252\252\002" # Uses: 4307
"\200\000\000\006" # Uses: 4388
"\001\327" # Uses: 4354
"U\035\026" # Uses: 4002
"\000\213" # Uses: 4156
"\377\377\377\377\377\377\002\202" # Uses: 3788
"\021\000\000 " # Uses: 3750
"1\0350\033\006\003U\004\003\014\024test intermeditea ca" # Uses: 3556
"\377\377\377\377\377\377\377\200" # Uses: 3471
"\001\000\000\000\000\000\000\211" # Uses: 3463
"\311\001\000\000" # Uses: 3381
"\001\000\000\000\000\000\000\003" # Uses: 3333
"\001\000\000\000\000\000\000\202" # Uses: 3381
"1\0350\033\006\003U\004\003\014\024tes\210\337\266\221termediate ca" # Uses: 3186
"\006\000\000\000\000\000\000\000" # Uses: 3229
"\021\000" # Uses: 3156
"h\000\000\000\000\000\000\000" # Uses: 3208
"~X\000\000\000\000\000\000" # Uses: 3176
"\001\000\000\000\000\000\001\337" # Uses: 3133
"\001\000\000\000\000\000\001&" # Uses: 3206
"7\000\000\000\000\000\000\000" # Uses: 3158
"\301\000\000\023" # Uses: 3152
"\377\377" # Uses: 3050
"\000\000\000\000\000\000\001=" # Uses: 3057
"A\000\000\014" # Uses: 2991
"\376\377\377\356" # Uses: 2958
"1\0350\033\006\003U\004\003\014\024test ih\000\000\000\000\000\000\000ate ca" # Uses: 2907
"\012\000\000\000\000\000\000\000" # Uses: 2766
"\361\001\000\000\000\000\000\000" # Uses: 2732
"\000\000\000\000\000\000\000\024" # Uses: 2751
"\277\000\000=" # Uses: 2663
"\030\000\000\000\000\000\000\000" # Uses: 2573
"\201\000\000\000" # Uses: 2447
"\201?\000\300" # Uses: 2335
"\000\000\000\000\000\000\0220" # Uses: 2387
"\377\377\377\377\377\377\377\001" # Uses: 2232
"\010\000\000\000" # Uses: 2076
"\016\000\000 " # Uses: 1998
"\001\000\000\025" # Uses: 1918
"\177\000\000\001" # Uses: 1813
"'\000" # Uses: 1803
"\237\000\000\000" # Uses: 1740
"\377\377\377\017" # Uses: 1567
"\000\000\000\000\000\000\000\010" # Uses: 1473
"\000\000\000\000\000\000\001\315" # Uses: 1373
"\300\000\000\011" # Uses: 1018
"\005\000" # Uses: 732
"\010\000\000\000\000\000\000\000" # Uses: 765
###### End of recommended dictionary. ######
Done 9382722 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.uvgAgunF1T corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.4ENmiQULQz corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\005\000" # Uses: 7416
"Blocmed;m!PaR\012ts" # Uses: 7183
"LimitedSubje" # Uses: 7020
"\377\377\377\366" # Uses: 6956
"\001\000\000\000\000\000\305\364" # Uses: 7019
"\376\377\377\366" # Uses: 6942
"\011\000" # Uses: 6716
"\013\000" # Uses: 6711
"Cont]entTy" # Uses: 6470
"\001\020" # Uses: 6506
"NumParstne" # Uses: 6203
"\002\251_CC\020\031\351\334\"_\005\364\0313\001\220\336\264\243\361\206\234\252\311\204+@=\313\356w" # Uses: 5993
"\377\377\377\377\377\377\377/" # Uses: 5676
"5\000\000\000\000\000\000\000" # Uses: 5373
"\010\000\000\000\000\000\000\000" # Uses: 5218
"\027\001\000\000\000\000\000\000" # Uses: 5079
"\377\377\377\033" # Uses: 5235
"\000\000\000\000\000\000\000\001" # Uses: 5202
"ContenwType" # Uses: 5099
"\307\000\000\000\000\000\000\000" # Uses: 5153
"@4r\326\023*\000\000" # Uses: 5044
"BG" # Uses: 5048
"\001\014" # Uses: 5000
"\377\377\377\377\377\377\377\230" # Uses: 5155
"6\316u\355\352\200o\011\205\024V\203)NT\333\337\360/\310!\207\014\365\006z0\215\025\004\276:" # Uses: 5056
"\000]" # Uses: 5074
"LimitedS" # Uses: 5038
"G\037x\326\023*\000\000" # Uses: 5105
"\376\377\377\177\000\000\000\000" # Uses: 4995
"\"\000\000\000" # Uses: 4953
"\363\377\377\377" # Uses: 4883
"\001\000\000\000\000\000\000\024" # Uses: 5031
"\377\377\377\011" # Uses: 4879
"M(f%\000\000\000\000" # Uses: 4971
"\000\000\000\000\177\377\377\377" # Uses: 4967
"\000\000\000\034" # Uses: 4845
"\001\000\000\000\000\000\000\016" # Uses: 4851
"\001\000\000\000\000\016\034\374" # Uses: 4709
"\007\000" # Uses: 4722
"\377\377\377\035" # Uses: 4614
"\377\377\377\005" # Uses: 4434
"\033\000" # Uses: 4457
"\377\014" # Uses: 4450
"\002\000" # Uses: 4293
"\377\024" # Uses: 4264
"\025\000" # Uses: 4215
"\025\000\000\000\000\000\000\000" # Uses: 4067
"\021\000\000\000\000\000\000\000" # Uses: 4183
"\377\377\377l" # Uses: 3990
"\377\377\377\002" # Uses: 3677
"\315\377\377\377" # Uses: 3635
"ContentType" # Uses: 3411
"ContentTy7e" # Uses: 2976
"Sequena" # Uses: 2803
"\371\377\377\377" # Uses: 2909
"Vers!ion" # Uses: 2784
"\367\002\000\000\000\000\000\000" # Uses: 2665
"\005\000\000\000" # Uses: 2399
"'\001\000\000\000\000\000\000" # Uses: 2349
"&\000\000\000\000\000\000\000" # Uses: 2377
"t\000" # Uses: 2422
"\001\000\000U" # Uses: 2367
"8\032?\307\250\260\202\372(a:M\007\362\307U?N\031\030\356\007\312\251\350\267\316\336Z\234\240j" # Uses: 2446
"\006\001\000\000\000\000\000\000" # Uses: 2340
"\032\000\000\000\000\000\000\000" # Uses: 2310
"\020\000\000\000\000\000\000\000" # Uses: 2193
"\001\000\000\000\000\000\000\011" # Uses: 2073
"Blockcts" # Uses: 2020
"T\000\000\000" # Uses: 1654
"\356\377\377\377" # Uses: 1550
"\377\377\377\020" # Uses: 1543
"Seqemar" # Uses: 1526
"\377\033" # Uses: 1474
"\000\014" # Uses: 1563
"\011\000\000\000" # Uses: 936
"\000\000\000\000\000\000\000\012" # Uses: 921
"\001\000\000\020" # Uses: 787
"\014\000\000\000" # Uses: 582
###### End of recommended dictionary. ######
Done 22278465 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.4ENmiQULQz corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.qTDnlIUsdf corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\376" # Uses: 2889
"\001\000\000\010" # Uses: 2728
"\377\000" # Uses: 2852
"\001\000\000\000\000\000\000\017" # Uses: 2777
"\317\375\000\000" # Uses: 2765
"z2" # Uses: 2783
"1\000\000\000\000\000\000\000" # Uses: 2623
"\257\260" # Uses: 2606
"\001\0003;" # Uses: 2461
"15" # Uses: 2502
"<\377" # Uses: 2546
"\377\377\377\377\377\377\377~" # Uses: 2513
"4\000\000\000\000\000\000\000" # Uses: 2526
"/\002" # Uses: 2480
"\021\000\000\000" # Uses: 2409
"\000\000" # Uses: 2398
"[\000\000\000\000\000\000\000" # Uses: 2356
"\357\375\000\000" # Uses: 2356
"55" # Uses: 2345
"\376\377\000\000" # Uses: 2262
"10\000\000" # Uses: 2212
"\377\377/Z" # Uses: 2221
")\000\000\000\000\000\000\000" # Uses: 2260
"Q\000\000\000\000\000\000\000" # Uses: 2227
"\001\000\000\000\000\000\0002" # Uses: 2273
"\011\000\000\000\000\000\000\000" # Uses: 2085
"\225\377\000\000" # Uses: 2088
"\005\000" # Uses: 2140
"23\000\000" # Uses: 2011
"\377\377\377\377\377\377\000\000" # Uses: 1918
"\377\377" # Uses: 1991
"\032\000\000\000\000\000\000\000" # Uses: 1932
"x\000\000\000\000\000\000\000" # Uses: 2006
"16\000\000" # Uses: 1918
"\000\000\000 " # Uses: 1923
"\000\0000\002" # Uses: 1785
"\014\000" # Uses: 1688
"\002(" # Uses: 1579
"\376\376" # Uses: 1579
"\246\317\000\000" # Uses: 1524
"\007\000\000\300" # Uses: 1519
"\320\375" # Uses: 1559
"\033\000\000\300" # Uses: 1494
"\034\000\000\300" # Uses: 1448
"\001\000z[" # Uses: 1416
"\001\000\000\000\000\000\000," # Uses: 1368
"\000\000\375\360" # Uses: 1465
"~h\000\000\000\000\000\000" # Uses: 1373
"\015\000\000\000\000\000\000\000" # Uses: 1318
"\377\377\000\000" # Uses: 1350
"\177\000" # Uses: 1306
"\377\377KD" # Uses: 1272
"\201\000" # Uses: 1331
"X\000\000\000\000\000\000\000" # Uses: 1202
"1\377" # Uses: 1214
"<\013" # Uses: 1134
":;" # Uses: 1061
"\001\000" # Uses: 1114
"\001\000Z\027" # Uses: 1017
"\377\020" # Uses: 1103
"&\000\000\000\000\000\000\000" # Uses: 928
"\001\000\000\000\000\000\000\005" # Uses: 908
"\0041\000\000" # Uses: 962
"\377\374" # Uses: 930
"\001\010" # Uses: 759
"\377\377\377\377\377\377\377." # Uses: 724
"\000\000\000\200" # Uses: 745
"\000\377" # Uses: 691
"\001\000\000\000\000\000\000d" # Uses: 683
"PO\000\000" # Uses: 664
"\001\000\012 " # Uses: 662
"\037\364" # Uses: 575
"\376\377" # Uses: 530
"\377\377\377\377\377\377\377\014" # Uses: 574
"\377\377\377\377\377\377\377\001" # Uses: 576
"\000\000\000\000\000\000\000^" # Uses: 498
"\000\000\000\000\000\000\000\012" # Uses: 347
"~\000\000\000\000\000\000\000" # Uses: 78
###### End of recommended dictionary. ######
Done 5323894 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.qTDnlIUsdf corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.d4iHajsPap corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 59
```
#1808455	REDUCE cov: 1671 ft: 10659 corp: 2500/285Kb lim: 810 exec/s: 31727 rss: 42Mb L: 282/794 MS: 1 EraseBytes-
#1808501	REDUCE cov: 1671 ft: 10659 corp: 2500/285Kb lim: 810 exec/s: 31728 rss: 42Mb L: 224/794 MS: 1 EraseBytes-
#1808589	REDUCE cov: 1671 ft: 10659 corp: 2500/284Kb lim: 810 exec/s: 31729 rss: 42Mb L: 324/794 MS: 3 CMP-InsertByte-CrossOver- DE: "!27."-
#1808702	REDUCE cov: 1671 ft: 10659 corp: 2500/284Kb lim: 810 exec/s: 31731 rss: 42Mb L: 418/794 MS: 3 ChangeBit-InsertByte-EraseBytes-
#1808737	REDUCE cov: 1671 ft: 10659 corp: 2500/284Kb lim: 810 exec/s: 31732 rss: 42Mb L: 103/794 MS: 5 InsertByte-ChangeBit-ChangeByte-ChangeASCIIInt-EraseBytes-
#1808914	REDUCE cov: 1671 ft: 10659 corp: 2500/284Kb lim: 810 exec/s: 31735 rss: 42Mb L: 116/794 MS: 2 PersAutoDict-EraseBytes- DE: "\334\332\316\375\263U\000\000"-
#1808936	REDUCE cov: 1671 ft: 10659 corp: 2500/284Kb lim: 810 exec/s: 31735 rss: 42Mb L: 16/794 MS: 2 InsertByte-EraseBytes-
#1808998	REDUCE cov: 1671 ft: 10659 corp: 2500/284Kb lim: 810 exec/s: 31736 rss: 42Mb L: 20/794 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\244\376"-
#1809390	NEW    cov: 1671 ft: 10661 corp: 2501/285Kb lim: 810 exec/s: 31743 rss: 42Mb L: 438/794 MS: 2 CrossOver-CMP- DE: "::1"-
#1809759	REDUCE cov: 1671 ft: 10661 corp: 2501/285Kb lim: 810 exec/s: 31750 rss: 42Mb L: 709/794 MS: 4 ChangeBit-ChangeBit-EraseBytes-CopyPart-
#1809915	REDUCE cov: 1671 ft: 10661 corp: 2501/285Kb lim: 810 exec/s: 31752 rss: 42Mb L: 10/794 MS: 1 EraseBytes-
#1810002	REDUCE cov: 1671 ft: 10661 corp: 2501/285Kb lim: 810 exec/s: 31754 rss: 42Mb L: 43/794 MS: 2 ShuffleBytes-EraseBytes-
#1810154	REDUCE cov: 1671 ft: 10661 corp: 2501/285Kb lim: 810 exec/s: 31757 rss: 42Mb L: 16/794 MS: 2 ShuffleBytes-EraseBytes-
#1810160	REDUCE cov: 1671 ft: 10661 corp: 2501/285Kb lim: 810 exec/s: 31757 rss: 42Mb L: 37/794 MS: 1 EraseBytes-
#1810458	REDUCE cov: 1671 ft: 10661 corp: 2501/285Kb lim: 810 exec/s: 31762 rss: 42Mb L: 532/794 MS: 3 CopyPart-InsertRepeatedBytes-EraseBytes-
#1810696	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31766 rss: 42Mb L: 349/794 MS: 3 ChangeBit-InsertByte-CopyPart-
#1810944	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31770 rss: 42Mb L: 25/794 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#1811416	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31779 rss: 42Mb L: 11/794 MS: 2 ChangeBinInt-EraseBytes-
#1811642	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31783 rss: 42Mb L: 18/794 MS: 1 EraseBytes-
#1812098	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31791 rss: 42Mb L: 15/794 MS: 1 EraseBytes-
#1812254	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31793 rss: 42Mb L: 38/794 MS: 1 EraseBytes-
#1812725	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31802 rss: 42Mb L: 54/794 MS: 1 EraseBytes-
#1812738	REDUCE cov: 1671 ft: 10662 corp: 2502/285Kb lim: 810 exec/s: 31802 rss: 42Mb L: 33/794 MS: 3 ChangeASCIIInt-CopyPart-EraseBytes-
#1812749	REDUCE cov: 1671 ft: 10666 corp: 2503/285Kb lim: 810 exec/s: 31802 rss: 42Mb L: 146/794 MS: 1 CopyPart-
#1812775	REDUCE cov: 1671 ft: 10666 corp: 2503/285Kb lim: 810 exec/s: 31803 rss: 42Mb L: 291/794 MS: 1 EraseBytes-
#1812806	REDUCE cov: 1671 ft: 10666 corp: 2503/285Kb lim: 810 exec/s: 31803 rss: 42Mb L: 9/794 MS: 1 EraseBytes-
#1813020	REDUCE cov: 1671 ft: 10668 corp: 2504/286Kb lim: 810 exec/s: 31807 rss: 42Mb L: 808/808 MS: 4 CopyPart-ChangeASCIIInt-ChangeByte-CopyPart-
#1813096	REDUCE cov: 1671 ft: 10668 corp: 2504/286Kb lim: 810 exec/s: 31808 rss: 42Mb L: 126/808 MS: 1 EraseBytes-
#1813571	REDUCE cov: 1671 ft: 10668 corp: 2504/286Kb lim: 810 exec/s: 31817 rss: 42Mb L: 449/808 MS: 5 ShuffleBytes-CMP-ChangeByte-CMP-EraseBytes- DE: "\376\377\377\377\377\377\377\377"-"\000\000\000\000\000\000\000\000"-
#1813574	REDUCE cov: 1671 ft: 10671 corp: 2505/286Kb lim: 810 exec/s: 31817 rss: 42Mb L: 67/808 MS: 3 CopyPart-CrossOver-CrossOver-
#1813575	NEW    cov: 1672 ft: 10672 corp: 2506/286Kb lim: 810 exec/s: 31817 rss: 42Mb L: 16/808 MS: 1 ChangeBinInt-
#1813636	REDUCE cov: 1672 ft: 10672 corp: 2506/286Kb lim: 810 exec/s: 31818 rss: 42Mb L: 505/808 MS: 1 EraseBytes-
#1813657	REDUCE cov: 1672 ft: 10672 corp: 2506/286Kb lim: 810 exec/s: 31818 rss: 42Mb L: 66/808 MS: 1 EraseBytes-
#1813979	REDUCE cov: 1672 ft: 10672 corp: 2506/286Kb lim: 810 exec/s: 31824 rss: 42Mb L: 17/808 MS: 2 ChangeByte-EraseBytes-
#1814164	REDUCE cov: 1672 ft: 10672 corp: 2506/286Kb lim: 810 exec/s: 31827 rss: 42Mb L: 15/808 MS: 5 ChangeBit-ChangeASCIIInt-ChangeBinInt-ChangeByte-EraseBytes-
#1814300	REDUCE cov: 1672 ft: 10672 corp: 2506/286Kb lim: 810 exec/s: 31829 rss: 42Mb L: 74/808 MS: 1 EraseBytes-
#1814666	REDUCE cov: 1672 ft: 10672 corp: 2506/286Kb lim: 810 exec/s: 31836 rss: 42Mb L: 12/808 MS: 1 EraseBytes-
#1814668	NEW    cov: 1672 ft: 10691 corp: 2507/286Kb lim: 810 exec/s: 31836 rss: 42Mb L: 478/808 MS: 2 CopyPart-CopyPart-
#1814830	REDUCE cov: 1672 ft: 10691 corp: 2507/286Kb lim: 810 exec/s: 31839 rss: 42Mb L: 88/808 MS: 2 ChangeASCIIInt-EraseBytes-
#1815227	REDUCE cov: 1672 ft: 10691 corp: 2507/286Kb lim: 810 exec/s: 31846 rss: 42Mb L: 66/808 MS: 2 CopyPart-EraseBytes-
#1815343	REDUCE cov: 1672 ft: 10691 corp: 2507/286Kb lim: 810 exec/s: 31848 rss: 42Mb L: 19/808 MS: 1 EraseBytes-
#1815414	REDUCE cov: 1672 ft: 10691 corp: 2507/286Kb lim: 810 exec/s: 31849 rss: 42Mb L: 26/808 MS: 1 EraseBytes-
#1815558	REDUCE cov: 1672 ft: 10691 corp: 2507/286Kb lim: 810 exec/s: 31851 rss: 42Mb L: 6/808 MS: 4 ChangeByte-InsertByte-ShuffleBytes-EraseBytes-
#1815965	NEW    cov: 1681 ft: 10706 corp: 2508/287Kb lim: 810 exec/s: 31859 rss: 42Mb L: 381/808 MS: 2 InsertRepeatedBytes-InsertByte-
#1816027	REDUCE cov: 1681 ft: 10706 corp: 2508/287Kb lim: 810 exec/s: 31860 rss: 42Mb L: 163/808 MS: 2 ChangeASCIIInt-EraseBytes-
#1816500	REDUCE cov: 1681 ft: 10706 corp: 2508/287Kb lim: 810 exec/s: 31318 rss: 42Mb L: 32/808 MS: 3 InsertRepeatedBytes-CMP-EraseBytes- DE: "olco"-
#1816606	REDUCE cov: 1681 ft: 10706 corp: 2508/287Kb lim: 810 exec/s: 31320 rss: 42Mb L: 109/808 MS: 1 EraseBytes-
#1816610	REDUCE cov: 1681 ft: 10748 corp: 2509/288Kb lim: 810 exec/s: 31320 rss: 42Mb L: 770/808 MS: 4 ChangeBit-ChangeByte-ChangeBit-CopyPart-

thread '<unnamed>' (5044) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5044== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 2 CMP-InsertRepeatedBytes- DE: "127.0.0."-; base unit: 4a629291ee232e44b69f817efcb53b47471f6706
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-e8bf1e6c0855f5261ff90b24ccf11355773aea49

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-e8bf1e6c0855f5261ff90b24ccf11355773aea49

Output of `std::fmt::Debug`:

	[49, 50, 32, 195, 104, 111, 115, 97, 120, 109, 111, 141, 205, 46, 115, 116, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 49, 50, 55, 46, 48, 46, 48, 46, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 64, 249, 255, 255, 255, 255, 255, 255, 255, 0, 0, 32, 221, 171, 46, 120, 110, 45, 45, 49, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 45, 49, 99, 100, 32, 221, 171, 46, 48, 76, 105, 105, 101, 115, 97, 195, 32, 223, 140, 48, 48, 32, 0]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-e8bf1e6c0855f5261ff90b24ccf11355773aea49

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-e8bf1e6c0855f5261ff90b24ccf11355773aea49

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.d4iHajsPap corpus/dns_hosts_parse`
```
reasons:
```
14800-#1816606	REDUCE cov: 1681 ft: 10706 corp: 2508/287Kb lim: 810 exec/s: 31320 rss: 42Mb L: 109/808 MS: 1 EraseBytes-
14801-#1816610	REDUCE cov: 1681 ft: 10748 corp: 2509/288Kb lim: 810 exec/s: 31320 rss: 42Mb L: 770/808 MS: 4 ChangeBit-ChangeByte-ChangeBit-CopyPart-
14802-
14803:thread '<unnamed>' (5044) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
14804-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
14805-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
14806-==5044== ERROR: libFuzzer: deadly signal
14807-NOTE: libFuzzer has rudimentary signal handlers.
14808-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
14809-SUMMARY: libFuzzer: deadly signal
14810-MS: 2 CMP-InsertRepeatedBytes- DE: "127.0.0."-; base unit: 4a629291ee232e44b69f817efcb53b47471f6706
14811-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-e8bf1e6c0855f5261ff90b24ccf11355773aea49
14812-
14813-────────────────────────────────────────────────────────────────────────────────
14814-
14815-Failing input:
14816-
14817-	artifacts/dns_hosts_parse/crash-e8bf1e6c0855f5261ff90b24ccf11355773aea49
14818-
14819-Output of `std::fmt::Debug`:
14820-
14821-	[49, 50, 32, 195, 104, 111, 115, 97, 120, 109, 111, 141, 205, 46, 115, 116, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 49, 50, 55, 46, 48, 46, 48, 46, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 64, 249, 255, 255, 255, 255, 255, 255, 255, 0, 0, 32, 221, 171, 46, 120, 110, 45, 45, 49, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 87, 45, 49, 99, 100, 32, 221, 171, 46, 48, 76, 105, 105, 101, 115, 97, 195, 32, 223, 140, 48, 48, 32, 0]
14822-
14823-Reproduce with:
14824-
14825-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-e8bf1e6c0855f5261ff90b24ccf11355773aea49
14826-
14827-Minimize test case with:
14828-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.JQJzBtpFh7 corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#281620	REDUCE cov: 44 ft: 64 corp: 24/556b lim: 2518 exec/s: 0 rss: 42Mb L: 83/114 MS: 2 CopyPart-EraseBytes-
#286405	REDUCE cov: 44 ft: 64 corp: 24/555b lim: 2562 exec/s: 0 rss: 42Mb L: 18/114 MS: 5 InsertByte-EraseBytes-CMP-CMP-CopyPart- DE: "\001\000"-"\001\000"-
#334246	REDUCE cov: 44 ft: 64 corp: 24/549b lim: 3035 exec/s: 0 rss: 42Mb L: 77/114 MS: 1 EraseBytes-
#349188	REDUCE cov: 44 ft: 64 corp: 24/548b lim: 3178 exec/s: 0 rss: 42Mb L: 17/114 MS: 2 PersAutoDict-EraseBytes- DE: "\377\002"-
#402478	REDUCE cov: 44 ft: 64 corp: 24/540b lim: 3706 exec/s: 0 rss: 42Mb L: 69/114 MS: 5 ShuffleBytes-ChangeByte-CopyPart-ChangeByte-EraseBytes-
#418219	REDUCE cov: 44 ft: 64 corp: 24/539b lim: 3860 exec/s: 0 rss: 42Mb L: 68/114 MS: 1 EraseBytes-
#431890	REDUCE cov: 44 ft: 64 corp: 24/537b lim: 3992 exec/s: 0 rss: 42Mb L: 66/114 MS: 1 EraseBytes-
#466484	REDUCE cov: 44 ft: 64 corp: 24/534b lim: 4096 exec/s: 0 rss: 42Mb L: 37/114 MS: 4 CrossOver-PersAutoDict-CrossOver-EraseBytes- DE: "\377\002"-
#477417	REDUCE cov: 44 ft: 64 corp: 24/533b lim: 4096 exec/s: 0 rss: 42Mb L: 28/114 MS: 3 PersAutoDict-PersAutoDict-EraseBytes- DE: "\001\000"-"\377\002"-
#548579	REDUCE cov: 44 ft: 64 corp: 24/531b lim: 4096 exec/s: 0 rss: 42Mb L: 29/114 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#551811	REDUCE cov: 44 ft: 64 corp: 24/530b lim: 4096 exec/s: 0 rss: 42Mb L: 113/113 MS: 2 EraseBytes-ChangeBinInt-
#583776	REDUCE cov: 44 ft: 64 corp: 24/529b lim: 4096 exec/s: 0 rss: 42Mb L: 112/112 MS: 5 ChangeBinInt-PersAutoDict-CopyPart-ChangeASCIIInt-EraseBytes- DE: "\377\002"-
#589942	REDUCE cov: 44 ft: 64 corp: 24/527b lim: 4096 exec/s: 0 rss: 42Mb L: 110/110 MS: 1 EraseBytes-
#598174	REDUCE cov: 44 ft: 64 corp: 24/526b lim: 4096 exec/s: 0 rss: 42Mb L: 36/110 MS: 2 CrossOver-EraseBytes-
#607340	REDUCE cov: 44 ft: 64 corp: 24/525b lim: 4096 exec/s: 0 rss: 42Mb L: 109/109 MS: 1 EraseBytes-
#633682	REDUCE cov: 44 ft: 64 corp: 24/524b lim: 4096 exec/s: 0 rss: 42Mb L: 14/109 MS: 2 CrossOver-EraseBytes-
#732909	REDUCE cov: 44 ft: 64 corp: 24/521b lim: 4096 exec/s: 0 rss: 42Mb L: 34/109 MS: 2 CopyPart-EraseBytes-
#745801	REDUCE cov: 44 ft: 64 corp: 24/519b lim: 4096 exec/s: 0 rss: 42Mb L: 32/109 MS: 2 ShuffleBytes-EraseBytes-
#976946	REDUCE cov: 44 ft: 64 corp: 24/512b lim: 4096 exec/s: 0 rss: 42Mb L: 21/109 MS: 5 ChangeByte-EraseBytes-PersAutoDict-ChangeBit-CopyPart- DE: "\001\000"-
#1004833	REDUCE cov: 44 ft: 64 corp: 24/510b lim: 4096 exec/s: 0 rss: 42Mb L: 27/109 MS: 2 CrossOver-EraseBytes-
#1005466	REDUCE cov: 44 ft: 64 corp: 24/506b lim: 4096 exec/s: 0 rss: 42Mb L: 23/109 MS: 3 EraseBytes-ChangeBinInt-EraseBytes-
#1019082	REDUCE cov: 44 ft: 64 corp: 24/505b lim: 4096 exec/s: 0 rss: 42Mb L: 22/109 MS: 1 EraseBytes-
#1028456	REDUCE cov: 44 ft: 64 corp: 24/504b lim: 4096 exec/s: 0 rss: 42Mb L: 20/109 MS: 4 CopyPart-ShuffleBytes-EraseBytes-EraseBytes-
#1065016	REDUCE cov: 44 ft: 64 corp: 24/502b lim: 4096 exec/s: 0 rss: 42Mb L: 107/107 MS: 5 ChangeByte-InsertByte-EraseBytes-ChangeBit-PersAutoDict- DE: "\377\002"-
#1128429	REDUCE cov: 44 ft: 64 corp: 24/501b lim: 4096 exec/s: 0 rss: 42Mb L: 19/107 MS: 3 ChangeByte-CMP-EraseBytes- DE: "\000\000\000\000"-
#1197851	REDUCE cov: 44 ft: 64 corp: 24/495b lim: 4096 exec/s: 0 rss: 42Mb L: 27/107 MS: 2 CrossOver-EraseBytes-
#1222675	REDUCE cov: 44 ft: 64 corp: 24/494b lim: 4096 exec/s: 0 rss: 42Mb L: 31/107 MS: 4 CopyPart-EraseBytes-PersAutoDict-CopyPart- DE: "\001\000"-
#1473239	REDUCE cov: 44 ft: 64 corp: 24/492b lim: 4096 exec/s: 0 rss: 42Mb L: 25/107 MS: 4 CopyPart-PersAutoDict-EraseBytes-EraseBytes- DE: "\001\000"-
#1681541	REDUCE cov: 44 ft: 64 corp: 24/491b lim: 4096 exec/s: 0 rss: 42Mb L: 30/107 MS: 2 ShuffleBytes-EraseBytes-
#1713588	REDUCE cov: 44 ft: 64 corp: 24/490b lim: 4096 exec/s: 0 rss: 42Mb L: 106/106 MS: 2 EraseBytes-ChangeBinInt-
#1951439	REDUCE cov: 44 ft: 64 corp: 24/489b lim: 4096 exec/s: 1951439 rss: 42Mb L: 35/106 MS: 3 PersAutoDict-CrossOver-EraseBytes- DE: "\377\002"-
#2008735	REDUCE cov: 44 ft: 64 corp: 24/488b lim: 4096 exec/s: 2008735 rss: 42Mb L: 34/106 MS: 1 EraseBytes-
#2121634	REDUCE cov: 44 ft: 64 corp: 24/487b lim: 4096 exec/s: 2121634 rss: 42Mb L: 105/105 MS: 4 ChangeBit-EraseBytes-CopyPart-PersAutoDict- DE: "\377\002"-
#2193853	REDUCE cov: 44 ft: 64 corp: 24/485b lim: 4096 exec/s: 2193853 rss: 42Mb L: 32/105 MS: 4 CopyPart-ShuffleBytes-EraseBytes-CopyPart-
#2197485	REDUCE cov: 44 ft: 64 corp: 24/484b lim: 4096 exec/s: 2197485 rss: 42Mb L: 29/105 MS: 2 CrossOver-EraseBytes-
#2533268	REDUCE cov: 44 ft: 64 corp: 24/482b lim: 4096 exec/s: 2533268 rss: 42Mb L: 103/103 MS: 3 CMP-CopyPart-EraseBytes- DE: "\001\000"-
#2599626	REDUCE cov: 44 ft: 64 corp: 24/478b lim: 4096 exec/s: 2599626 rss: 42Mb L: 62/103 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#3386840	REDUCE cov: 44 ft: 64 corp: 24/476b lim: 4096 exec/s: 3386840 rss: 42Mb L: 23/103 MS: 4 CrossOver-ChangeBinInt-ChangeBit-EraseBytes-
#3443073	REDUCE cov: 44 ft: 64 corp: 24/475b lim: 4096 exec/s: 3443073 rss: 42Mb L: 21/103 MS: 3 CopyPart-EraseBytes-CMP- DE: "\377\377"-
#3785887	REDUCE cov: 44 ft: 64 corp: 24/474b lim: 4096 exec/s: 1892943 rss: 42Mb L: 31/103 MS: 2 InsertByte-EraseBytes-
#3941426	REDUCE cov: 44 ft: 64 corp: 24/465b lim: 4096 exec/s: 1970713 rss: 42Mb L: 94/94 MS: 4 InsertRepeatedBytes-ChangeBit-ShuffleBytes-EraseBytes-
#3974574	REDUCE cov: 44 ft: 64 corp: 24/464b lim: 4096 exec/s: 1987287 rss: 42Mb L: 93/93 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#4113451	REDUCE cov: 44 ft: 64 corp: 24/463b lim: 4096 exec/s: 2056725 rss: 42Mb L: 28/93 MS: 2 EraseBytes-CrossOver-
#4194304	pulse  cov: 44 ft: 64 corp: 24/463b lim: 4096 exec/s: 2097152 rss: 42Mb
#4382044	REDUCE cov: 44 ft: 64 corp: 24/461b lim: 4096 exec/s: 2191022 rss: 42Mb L: 91/91 MS: 3 CopyPart-InsertByte-EraseBytes-
#4396235	REDUCE cov: 44 ft: 64 corp: 24/460b lim: 4096 exec/s: 2198117 rss: 42Mb L: 90/90 MS: 1 EraseBytes-
#4475731	REDUCE cov: 44 ft: 64 corp: 24/458b lim: 4096 exec/s: 2237865 rss: 42Mb L: 88/88 MS: 1 EraseBytes-
#5221403	REDUCE cov: 44 ft: 64 corp: 24/457b lim: 4096 exec/s: 2610701 rss: 42Mb L: 87/87 MS: 2 CopyPart-EraseBytes-
#5311110	REDUCE cov: 44 ft: 64 corp: 24/456b lim: 4096 exec/s: 2655555 rss: 42Mb L: 30/87 MS: 2 CopyPart-EraseBytes-
#5639947	REDUCE cov: 44 ft: 64 corp: 24/455b lim: 4096 exec/s: 1879982 rss: 42Mb L: 86/86 MS: 2 EraseBytes-CopyPart-
#5654003	REDUCE cov: 44 ft: 64 corp: 24/454b lim: 4096 exec/s: 1884667 rss: 42Mb L: 85/85 MS: 1 EraseBytes-
#5660349	REDUCE cov: 44 ft: 64 corp: 24/453b lim: 4096 exec/s: 1886783 rss: 42Mb L: 84/84 MS: 1 EraseBytes-
#6650456	REDUCE cov: 44 ft: 64 corp: 24/443b lim: 4096 exec/s: 2216818 rss: 42Mb L: 52/84 MS: 2 EraseBytes-CrossOver-
#6667623	REDUCE cov: 44 ft: 64 corp: 24/442b lim: 4096 exec/s: 2222541 rss: 42Mb L: 51/84 MS: 2 EraseBytes-InsertByte-
#6742403	REDUCE cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 2247467 rss: 42Mb L: 29/84 MS: 5 CrossOver-PersAutoDict-CopyPart-ShuffleBytes-EraseBytes- DE: "\377\002"-
#7046320	REDUCE cov: 44 ft: 64 corp: 24/437b lim: 4096 exec/s: 2348773 rss: 42Mb L: 47/84 MS: 2 EraseBytes-CopyPart-
#7398373	REDUCE cov: 44 ft: 64 corp: 24/436b lim: 4096 exec/s: 1849593 rss: 42Mb L: 46/84 MS: 3 EraseBytes-CrossOver-PersAutoDict- DE: "\001\000"-
#7427351	REDUCE cov: 44 ft: 64 corp: 24/435b lim: 4096 exec/s: 1856837 rss: 42Mb L: 45/84 MS: 3 ChangeByte-CopyPart-EraseBytes-
#7708229	REDUCE cov: 44 ft: 64 corp: 24/434b lim: 4096 exec/s: 1927057 rss: 42Mb L: 83/83 MS: 3 ShuffleBytes-CopyPart-EraseBytes-
#8098087	REDUCE cov: 44 ft: 64 corp: 24/432b lim: 4096 exec/s: 2024521 rss: 42Mb L: 81/81 MS: 3 CopyPart-CMP-EraseBytes- DE: "\377\377"-
#8388608	pulse  cov: 44 ft: 64 corp: 24/432b lim: 4096 exec/s: 2097152 rss: 42Mb
#8607325	REDUCE cov: 44 ft: 64 corp: 24/431b lim: 4096 exec/s: 2151831 rss: 42Mb L: 27/81 MS: 3 EraseBytes-CopyPart-CrossOver-
#10243038	REDUCE cov: 44 ft: 64 corp: 24/430b lim: 4096 exec/s: 2048607 rss: 42Mb L: 80/80 MS: 3 EraseBytes-CopyPart-CopyPart-
#10754425	REDUCE cov: 44 ft: 64 corp: 24/429b lim: 4096 exec/s: 1792404 rss: 42Mb L: 79/79 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#11479849	REDUCE cov: 44 ft: 64 corp: 24/428b lim: 4096 exec/s: 1913308 rss: 42Mb L: 78/78 MS: 4 CopyPart-CrossOver-ChangeBit-EraseBytes-
#13693547	REDUCE cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1956221 rss: 42Mb L: 77/77 MS: 3 EraseBytes-EraseBytes-CopyPart-
#16777216	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1864135 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1864135 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1813753 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1813753 rss: 42Mb
#217675112	DONE   cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1798967 rss: 42Mb
###### Recommended dictionary. ######
"\377\002" # Uses: 3437505
"\001\000\000\000" # Uses: 3385727
"\001\000" # Uses: 3431245
"\012\000\000\000\000\000\000\000" # Uses: 3283922
"\000\000\000\000" # Uses: 3355863
"\377\377" # Uses: 3363734
###### End of recommended dictionary. ######
Done 217675112 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.JQJzBtpFh7 corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.QJ3gcoeYTE corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#25813122	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263399 rss: 42Mb L: 84/3084 MS: 3 ShuffleBytes-EraseBytes-ChangeBit-
#26037623	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263006 rss: 42Mb L: 1254/3084 MS: 1 CrossOver-
#26228881	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262288 rss: 42Mb L: 21/3084 MS: 3 InsertByte-EraseBytes-ShuffleBytes-
#26413368	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 264133 rss: 42Mb L: 40/3084 MS: 2 CMP-EraseBytes- DE: "\003www\006google\003co\327\000\000\001\000\001"-
#26716096	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 261922 rss: 42Mb L: 43/3084 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#26732510	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262083 rss: 42Mb L: 131/3084 MS: 4 ChangeBinInt-ChangeBit-ShuffleBytes-EraseBytes-
#26758368	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262336 rss: 42Mb L: 33/3084 MS: 3 InsertByte-ShuffleBytes-EraseBytes-
#26965434	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 264367 rss: 42Mb L: 34/3084 MS: 1 EraseBytes-
#26970755	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 261851 rss: 42Mb L: 28/3084 MS: 1 EraseBytes-
#26992706	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262065 rss: 42Mb L: 32/3084 MS: 1 EraseBytes-
#27577740	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262645 rss: 42Mb L: 49/3084 MS: 4 CopyPart-EraseBytes-ChangeByte-ChangeBit-
#27647864	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263312 rss: 42Mb L: 32/3084 MS: 4 CopyPart-ChangeBit-InsertByte-CrossOver-
#27856580	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262797 rss: 42Mb L: 29/3084 MS: 1 EraseBytes-
#27977071	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263934 rss: 42Mb L: 27/3084 MS: 1 EraseBytes-
#28465808	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263572 rss: 42Mb L: 22/3084 MS: 2 CrossOver-EraseBytes-
#28914761	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262861 rss: 42Mb L: 1404/3084 MS: 3 EraseBytes-ChangeBit-InsertRepeatedBytes-
#29069177	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 261884 rss: 42Mb L: 3081/3081 MS: 1 CrossOver-
#29203998	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263099 rss: 42Mb L: 2986/3081 MS: 1 EraseBytes-
#29426685	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262738 rss: 42Mb L: 134/3081 MS: 2 ChangeBit-EraseBytes-
#29592404	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 261879 rss: 42Mb L: 21/3081 MS: 4 ShuffleBytes-ShuffleBytes-ChangeBinInt-EraseBytes-
#30257378	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263107 rss: 42Mb L: 185/3081 MS: 4 ChangeBit-EraseBytes-CopyPart-CrossOver-
#30265589	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263179 rss: 42Mb L: 1525/3081 MS: 1 EraseBytes-
#30420102	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262242 rss: 42Mb L: 15/3081 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\001\000"-
#30668640	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262125 rss: 42Mb L: 1521/3081 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#30694651	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262347 rss: 42Mb L: 176/3081 MS: 1 EraseBytes-
#30842764	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263613 rss: 42Mb L: 158/3081 MS: 3 ShuffleBytes-PersAutoDict-EraseBytes- DE: "\001\000"-
#30932110	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262136 rss: 42Mb L: 174/3081 MS: 1 EraseBytes-
#31557321	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 262977 rss: 42Mb L: 172/3081 MS: 1 EraseBytes-
#31647472	REDUCE cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 263728 rss: 42Mb L: 1393/3081 MS: 1 EraseBytes-
#31686467	DONE   cov: 247 ft: 694 corp: 129/27Kb lim: 4096 exec/s: 261871 rss: 42Mb
###### Recommended dictionary. ######
"\001\000" # Uses: 71342
"\000\000\000\000" # Uses: 71569
"\377\377\377\377" # Uses: 71014
"\377\377\377\377\377\377\377\377" # Uses: 71000
"\001\000\000\000" # Uses: 71053
"\000\000\000\000\000\000\000\000" # Uses: 70779
"\005\000\000\000\000\000\000\000" # Uses: 70869
"\003www\006google\003com\000\010\001\000\001" # Uses: 69739
"\001\000\000\000\000\000\000\000" # Uses: 71059
"\377\377\377\377\377\377\377?" # Uses: 70957
"\000\014\001\000\001" # Uses: 70203
"\003w%w\006google\003com\000\000\001\000\001" # Uses: 69551
"\376\377\377\373" # Uses: 70481
"\330\330\000\000\000\000\000\000" # Uses: 70776
"\011\252\252\252\252\252\252\252" # Uses: 70851
"\003\000\000\000" # Uses: 70235
"\001\374" # Uses: 70262
"\000\002,\000\001" # Uses: 70783
"\003www\006google\003com\000\000\005\000\001" # Uses: 69199
"\004nam\345\004test\000\000\034\000\001" # Uses: 69282
"\015\000\000\000\000\000\000\000" # Uses: 70589
"\001\000\000*" # Uses: 70531
"\004name\004test\000\000\034\000\001" # Uses: 69020
"#\000\000\000\000\000\000\000" # Uses: 69976
"\377\377\377\004" # Uses: 69931
"\003www\006google\003com\000\000\001\000\001" # Uses: 68394
"\003www\006g\207ogle\003com\000\000\001\000\001" # Uses: 69098
"\004name\004t\233\223t\000\000\034\000\001" # Uses: 68717
"\376\377\377\374" # Uses: 68853
"\010\000" # Uses: 69400
"\003\000\000\000\000\000\000\000" # Uses: 68824
"\000\000\000Y" # Uses: 69349
"\240\377\377\377" # Uses: 65881
"\000\000\000\000\000\000\000\007" # Uses: 63436
"\371\377\377\377" # Uses: 58927
"\003www\006google\003coE\000\000\001\000\001" # Uses: 56424
"/\000\000\000\000\000\000\000" # Uses: 52738
"\000w" # Uses: 52832
"\000www\006google\003com\000\000\001\000\001" # Uses: 50008
"\003www\006google\003cqm\000\000\001\000\001" # Uses: 47529
"\000\000\000\000\000\000\000X" # Uses: 45575
"\000\000\000\000\000\000\000\377" # Uses: 45756
"\377\377\377\255" # Uses: 36620
"\000\000\000\000\000\000\003/" # Uses: 31841
"\000\371" # Uses: 30853
"\000l" # Uses: 29473
"\003www\006google\003co\327\000\000\001\000\001" # Uses: 10032
###### End of recommended dictionary. ######
Done 31686467 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.QJ3gcoeYTE corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.nCPxf9YlNN corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#1979316	REDUCE cov: 101 ft: 296 corp: 67/2353b lim: 4096 exec/s: 1979316 rss: 42Mb L: 125/137 MS: 2 CMP-EraseBytes- DE: "\001\000\000\000"-
#2166672	REDUCE cov: 101 ft: 296 corp: 67/2343b lim: 4096 exec/s: 2166672 rss: 42Mb L: 127/132 MS: 1 EraseBytes-
#2356078	REDUCE cov: 101 ft: 296 corp: 67/2341b lim: 4096 exec/s: 2356078 rss: 42Mb L: 85/132 MS: 1 EraseBytes-
#2368834	NEW    cov: 101 ft: 297 corp: 68/2426b lim: 4096 exec/s: 2368834 rss: 42Mb L: 85/132 MS: 1 CopyPart-
#2888980	REDUCE cov: 101 ft: 297 corp: 68/2424b lim: 4096 exec/s: 1444490 rss: 42Mb L: 13/132 MS: 3 EraseBytes-ChangeBit-CrossOver-
#2898012	REDUCE cov: 101 ft: 297 corp: 68/2422b lim: 4096 exec/s: 1449006 rss: 42Mb L: 11/132 MS: 2 CrossOver-EraseBytes-
#2952528	REDUCE cov: 101 ft: 297 corp: 68/2421b lim: 4096 exec/s: 1476264 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#2977458	REDUCE cov: 101 ft: 297 corp: 68/2419b lim: 4096 exec/s: 1488729 rss: 42Mb L: 8/132 MS: 5 InsertByte-EraseBytes-CMP-ShuffleBytes-CopyPart- DE: "\004\000"-
#3062774	REDUCE cov: 101 ft: 297 corp: 68/2418b lim: 4096 exec/s: 1531387 rss: 42Mb L: 7/132 MS: 1 EraseBytes-
#3258646	REDUCE cov: 101 ft: 297 corp: 68/2416b lim: 4096 exec/s: 1629323 rss: 42Mb L: 125/132 MS: 2 ChangeBit-EraseBytes-
#3274315	REDUCE cov: 101 ft: 297 corp: 68/2415b lim: 4096 exec/s: 1637157 rss: 42Mb L: 4/132 MS: 4 CopyPart-EraseBytes-InsertByte-ChangeByte-
#3755767	REDUCE cov: 101 ft: 301 corp: 69/2538b lim: 4096 exec/s: 1877883 rss: 42Mb L: 123/132 MS: 2 ShuffleBytes-CopyPart-
#4194304	pulse  cov: 101 ft: 301 corp: 69/2538b lim: 4096 exec/s: 1398101 rss: 42Mb
#4285090	REDUCE cov: 101 ft: 301 corp: 69/2537b lim: 4096 exec/s: 1428363 rss: 42Mb L: 124/132 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#4396757	NEW    cov: 101 ft: 304 corp: 70/2660b lim: 4096 exec/s: 1465585 rss: 42Mb L: 123/132 MS: 2 ShuffleBytes-CrossOver-
#4927718	NEW    cov: 101 ft: 308 corp: 71/2783b lim: 4096 exec/s: 1642572 rss: 42Mb L: 123/132 MS: 1 CopyPart-
#5525426	REDUCE cov: 101 ft: 308 corp: 71/2779b lim: 4096 exec/s: 1381356 rss: 42Mb L: 12/132 MS: 3 ShuffleBytes-EraseBytes-ShuffleBytes-
#5595262	REDUCE cov: 101 ft: 308 corp: 71/2778b lim: 4096 exec/s: 1398815 rss: 42Mb L: 11/132 MS: 1 EraseBytes-
#5622810	REDUCE cov: 101 ft: 308 corp: 71/2774b lim: 4096 exec/s: 1405702 rss: 42Mb L: 17/132 MS: 3 EraseBytes-ChangeBinInt-CopyPart-
#5628416	REDUCE cov: 101 ft: 308 corp: 71/2773b lim: 4096 exec/s: 1407104 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#5765238	REDUCE cov: 101 ft: 308 corp: 71/2772b lim: 4096 exec/s: 1441309 rss: 42Mb L: 86/132 MS: 2 ShuffleBytes-EraseBytes-
#6256644	REDUCE cov: 101 ft: 308 corp: 71/2770b lim: 4096 exec/s: 1564161 rss: 42Mb L: 123/132 MS: 1 EraseBytes-
#6670433	REDUCE cov: 101 ft: 309 corp: 72/2896b lim: 4096 exec/s: 1334086 rss: 42Mb L: 126/132 MS: 2 PersAutoDict-CopyPart- DE: "\001\000"-
#7102414	REDUCE cov: 101 ft: 309 corp: 72/2894b lim: 4096 exec/s: 1420482 rss: 42Mb L: 124/132 MS: 1 EraseBytes-
#8149597	REDUCE cov: 101 ft: 309 corp: 72/2892b lim: 4096 exec/s: 1358266 rss: 42Mb L: 8/132 MS: 3 EraseBytes-CMP-ShuffleBytes- DE: "\001\000"-
#8159069	REDUCE cov: 101 ft: 309 corp: 72/2891b lim: 4096 exec/s: 1359844 rss: 42Mb L: 7/132 MS: 2 CrossOver-EraseBytes-
#8215251	REDUCE cov: 101 ft: 309 corp: 72/2890b lim: 4096 exec/s: 1369208 rss: 42Mb L: 6/132 MS: 2 InsertByte-EraseBytes-
#8388608	pulse  cov: 101 ft: 309 corp: 72/2890b lim: 4096 exec/s: 1398101 rss: 42Mb
#8654580	REDUCE cov: 101 ft: 309 corp: 72/2879b lim: 4096 exec/s: 1442430 rss: 42Mb L: 10/132 MS: 4 ShuffleBytes-CrossOver-EraseBytes-EraseBytes-
#10840598	REDUCE cov: 101 ft: 309 corp: 72/2878b lim: 4096 exec/s: 1355074 rss: 42Mb L: 123/132 MS: 1 EraseBytes-
#11053255	REDUCE cov: 101 ft: 309 corp: 72/2877b lim: 4096 exec/s: 1381656 rss: 42Mb L: 123/132 MS: 2 ShuffleBytes-EraseBytes-
#11670611	REDUCE cov: 101 ft: 309 corp: 72/2876b lim: 4096 exec/s: 1296734 rss: 42Mb L: 85/132 MS: 1 EraseBytes-
#13807138	REDUCE cov: 101 ft: 309 corp: 72/2874b lim: 4096 exec/s: 1255194 rss: 42Mb L: 123/132 MS: 2 CrossOver-EraseBytes-
#15026649	REDUCE cov: 101 ft: 309 corp: 72/2872b lim: 4096 exec/s: 1252220 rss: 42Mb L: 90/132 MS: 1 EraseBytes-
#16777216	pulse  cov: 101 ft: 309 corp: 72/2872b lim: 4096 exec/s: 1290555 rss: 42Mb
#17046329	REDUCE cov: 101 ft: 309 corp: 72/2871b lim: 4096 exec/s: 1311256 rss: 42Mb L: 9/132 MS: 5 ShuffleBytes-ChangeASCIIInt-ChangeBinInt-EraseBytes-ChangeBit-
#17192180	REDUCE cov: 101 ft: 309 corp: 72/2869b lim: 4096 exec/s: 1322475 rss: 42Mb L: 7/132 MS: 1 EraseBytes-
#17993133	REDUCE cov: 101 ft: 309 corp: 72/2867b lim: 4096 exec/s: 1285223 rss: 42Mb L: 19/132 MS: 2 ChangeBit-EraseBytes-
#18375099	REDUCE cov: 101 ft: 309 corp: 72/2863b lim: 4096 exec/s: 1225006 rss: 42Mb L: 17/132 MS: 5 ChangeBit-CMP-InsertByte-CrossOver-EraseBytes- DE: "\003\000\000\000\000\000\000\000"-
#19904394	REDUCE cov: 101 ft: 309 corp: 72/2862b lim: 4096 exec/s: 1244024 rss: 42Mb L: 89/132 MS: 5 EraseBytes-ChangeBinInt-CrossOver-ChangeBit-CrossOver-
#20564972	REDUCE cov: 101 ft: 309 corp: 72/2861b lim: 4096 exec/s: 1285310 rss: 42Mb L: 16/132 MS: 3 CopyPart-EraseBytes-ChangeBit-
#28024461	REDUCE cov: 101 ft: 309 corp: 72/2859b lim: 4096 exec/s: 1218454 rss: 42Mb L: 19/132 MS: 4 ChangeByte-ChangeBinInt-EraseBytes-CrossOver-
#28456960	REDUCE cov: 101 ft: 309 corp: 72/2856b lim: 4096 exec/s: 1237259 rss: 42Mb L: 16/132 MS: 4 ShuffleBytes-ChangeByte-PersAutoDict-EraseBytes- DE: "\001\000"-
#32851723	REDUCE cov: 101 ft: 309 corp: 72/2853b lim: 4096 exec/s: 1216730 rss: 42Mb L: 7/132 MS: 3 ChangeByte-EraseBytes-CrossOver-
#33554432	pulse  cov: 101 ft: 309 corp: 72/2853b lim: 4096 exec/s: 1198372 rss: 42Mb
#35340240	REDUCE cov: 101 ft: 309 corp: 72/2850b lim: 4096 exec/s: 1178008 rss: 42Mb L: 4/132 MS: 2 ChangeBinInt-EraseBytes-
#43760410	REDUCE cov: 101 ft: 309 corp: 72/2848b lim: 4096 exec/s: 1182713 rss: 42Mb L: 83/132 MS: 5 PersAutoDict-ChangeByte-ChangeByte-ChangeBit-EraseBytes- DE: "\377\377"-
#44958187	REDUCE cov: 101 ft: 309 corp: 72/2846b lim: 4096 exec/s: 1183110 rss: 42Mb L: 5/132 MS: 2 EraseBytes-ChangeBinInt-
#49178151	REDUCE cov: 101 ft: 309 corp: 72/2842b lim: 4096 exec/s: 1170908 rss: 42Mb L: 4/132 MS: 4 EraseBytes-ChangeByte-CrossOver-CrossOver-
#49817199	REDUCE cov: 101 ft: 309 corp: 72/2826b lim: 4096 exec/s: 1158539 rss: 42Mb L: 67/132 MS: 3 EraseBytes-CopyPart-ChangeBit-
#60669682	REDUCE cov: 101 ft: 309 corp: 72/2825b lim: 4096 exec/s: 1166724 rss: 42Mb L: 5/132 MS: 3 EraseBytes-CopyPart-CrossOver-
#63583586	REDUCE cov: 101 ft: 309 corp: 72/2784b lim: 4096 exec/s: 1156065 rss: 42Mb L: 44/132 MS: 4 ChangeBinInt-EraseBytes-ChangeBit-ChangeByte-
#67108864	pulse  cov: 101 ft: 309 corp: 72/2784b lim: 4096 exec/s: 1157049 rss: 42Mb
#67942483	REDUCE cov: 101 ft: 309 corp: 72/2783b lim: 4096 exec/s: 1171422 rss: 42Mb L: 6/132 MS: 2 ChangeBit-EraseBytes-
#68700641	REDUCE cov: 101 ft: 309 corp: 72/2780b lim: 4096 exec/s: 1164417 rss: 42Mb L: 18/132 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#83683274	REDUCE cov: 101 ft: 309 corp: 72/2773b lim: 4096 exec/s: 1162267 rss: 42Mb L: 11/132 MS: 3 EraseBytes-CopyPart-ChangeBinInt-
#89988299	REDUCE cov: 101 ft: 309 corp: 72/2770b lim: 4096 exec/s: 1153696 rss: 42Mb L: 8/132 MS: 5 ChangeByte-CopyPart-CopyPart-EraseBytes-CopyPart-
#113373721	REDUCE cov: 101 ft: 309 corp: 72/2769b lim: 4096 exec/s: 1156874 rss: 42Mb L: 4/132 MS: 2 EraseBytes-ChangeBit-
#120676411	REDUCE cov: 101 ft: 309 corp: 72/2768b lim: 4096 exec/s: 1160350 rss: 42Mb L: 131/131 MS: 5 EraseBytes-ChangeBit-ChangeByte-PersAutoDict-PersAutoDict- DE: "\377\377\377\377\377\377\377\001"-"\316\377\377\372"-
#133987438	REDUCE cov: 101 ft: 309 corp: 72/2767b lim: 4096 exec/s: 1155064 rss: 42Mb L: 16/131 MS: 2 CrossOver-EraseBytes-
#134217728	pulse  cov: 101 ft: 309 corp: 72/2767b lim: 4096 exec/s: 1157049 rss: 42Mb
#139735673	DONE   cov: 101 ft: 309 corp: 72/2767b lim: 4096 exec/s: 1154840 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\010" # Uses: 855864
"\377\377" # Uses: 890067
"\377\377\377\377\377\377\377\001" # Uses: 855662
"\001\000" # Uses: 889347
"\377\377\377\377" # Uses: 883214
"\376\377\037\300" # Uses: 881709
"\316\377\377\372" # Uses: 879863
"\376\377\377\377\377\377\377\377" # Uses: 854994
"\001\000\000\000\000\000\000\000" # Uses: 852885
"\016\000\000\300" # Uses: 879926
"\021\000\000 " # Uses: 879279
"\000\000\000\000\000\000\000}" # Uses: 842452
"\001\000\000\000" # Uses: 865668
"\004\000" # Uses: 864712
"\003\000\000\000\000\000\000\000" # Uses: 729645
###### End of recommended dictionary. ######
Done 139735673 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.nCPxf9YlNN corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.hMhbzzotb2 corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"X\000\000\000" # Uses: 1095
"\000\000\000\000\000\000\012\030" # Uses: 1101
"\377\377\377\375" # Uses: 1125
"\001\000\000\000\000\000\000\001" # Uses: 1047
":scheme" # Uses: 1103
"\000\000\000\375" # Uses: 1028
"\377\377\377\377\377\377\377\011" # Uses: 983
"\000\033" # Uses: 973
"\000T" # Uses: 1064
"Z\000" # Uses: 997
"\377\011" # Uses: 987
"\001\000\000%" # Uses: 939
"\000_" # Uses: 1056
"\034\000" # Uses: 1012
"\377," # Uses: 967
" \000" # Uses: 982
"\000\000\000\000\000\000\000\010" # Uses: 964
"\377*" # Uses: 958
"\377\377\377\360" # Uses: 899
"\001\000\000\000\000\000\000b" # Uses: 898
"\341\001\000\000\000\000\000\000" # Uses: 940
"f\001\000\000\000\000\000\000" # Uses: 864
"\000\205" # Uses: 905
"\006\000\000\000\000\000\000\000" # Uses: 868
"\377\300\000\010" # Uses: 923
"\031\000" # Uses: 825
"server" # Uses: 807
"\000\340\377\345" # Uses: 822
"VUUUUUU\005" # Uses: 826
"\363\002\000\000\000\000\000\000" # Uses: 789
"cookie" # Uses: 823
"s\000\000\000" # Uses: 831
"B\000\000\000\000\000\000\000" # Uses: 792
"\000\000\000\374" # Uses: 757
"\377\377\377\377\377\377\002\211" # Uses: 784
"\000\000\371\010" # Uses: 755
"5\000" # Uses: 818
"\013\000" # Uses: 712
"\010\000\000\000\000\000\000\000" # Uses: 687
"s\000" # Uses: 664
"\001\000\000+" # Uses: 684
"\000\000\0005" # Uses: 707
"\001\"" # Uses: 711
":status" # Uses: 687
"\000\000\000\000\000\000\000\017" # Uses: 674
"\016\377\377\377\377\377\377\377" # Uses: 669
"\300\000\000\000\000\000\000\000" # Uses: 698
"^\000" # Uses: 690
"\377\377\377\002" # Uses: 622
"\373\000\000\000" # Uses: 654
"_\000" # Uses: 607
"\001\020" # Uses: 557
"\377\025" # Uses: 488
"\377S" # Uses: 485
"2\000\000\000\000\000\000\000" # Uses: 437
"\000\000\000\000\000\000\000\253" # Uses: 416
"\374\000\000\000" # Uses: 396
"\001\000\000\037" # Uses: 402
"\001\000\000\000\000\000\000\007" # Uses: 409
"\3776" # Uses: 371
"\017\000\000\000\000\000\000\000" # Uses: 359
"\377\377\377\377\377\377\001d" # Uses: 347
"\001\026" # Uses: 348
"\000\000\000\003" # Uses: 333
"\217\000" # Uses: 269
"\377\014" # Uses: 269
"\376\300\000\000" # Uses: 225
"\376\374\265\217" # Uses: 216
"\376\377\377\350" # Uses: 211
"\016\000\000\000\000\000\000\000" # Uses: 222
"\015\000" # Uses: 219
"\001\000\000\000\000\000\000\002" # Uses: 172
"\001+" # Uses: 170
"M\000\000\000" # Uses: 169
"\004\000\000\000\000\000\000\000" # Uses: 138
"\011\000" # Uses: 154
"\000\000\000\001" # Uses: 102
"\037\377\377\377\377\377\377\377" # Uses: 99
###### End of recommended dictionary. ######
Done 2149122 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.hMhbzzotb2 corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.lugW8XMK4U corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\020\377\377\005" # Uses: 283
"\013\013\013\013\013\013\013\013\013\013\000" # Uses: 307
"\377\377\377\377\377\377\377\000" # Uses: 266
"\005\005\005\005E" # Uses: 290
"\3774" # Uses: 298
"\014\000" # Uses: 304
"\0051\005\005\005" # Uses: 296
"\001\000\000\000\000\012\365\323" # Uses: 298
"\001\014" # Uses: 258
"\001\006\000\000\000\000\000\000" # Uses: 293
"\251\252\252\252\252\252\252\002" # Uses: 291
"\377\005\000\000\000\000\000\000" # Uses: 287
"7\000\000\000" # Uses: 290
"\005~\005\005\005" # Uses: 275
"\271\350\242\213.\272\350\002" # Uses: 277
"\001U" # Uses: 277
"\377\377\377\377\377\377\377\376" # Uses: 256
"\020\000\000\000" # Uses: 284
"\000\000\000\177" # Uses: 279
"\013\000\000\000\000\000\000\000" # Uses: 252
"\300\000\000\000\000\000\000\000" # Uses: 263
"\360\325\004\000\000\000\000\000" # Uses: 264
"\302\017\000\000" # Uses: 262
"\000\000\000\000\000\000\000\001" # Uses: 273
"\317\000\000\000\000\000\000\000" # Uses: 263
"\001\021" # Uses: 217
"\000\000\000\000\000\000\000\020" # Uses: 219
"\014\000\000\000\000\000\000\000" # Uses: 222
" \000\000\000\000\000\000\000" # Uses: 235
"E\005\005\377\377" # Uses: 240
"0\000\000\000\000\000\000\000" # Uses: 239
"\377\377\377\377\377\377\377\004" # Uses: 227
"\321\000\000\000\000\000" # Uses: 227
"\000\000\000\000\023\3326\275" # Uses: 200
"\005'\005\377\377" # Uses: 205
"\005\005%\005\005" # Uses: 198
"\030\001\000\000\000\000\000\000" # Uses: 213
">\000\000\000\000\000\000\000" # Uses: 225
"\023\000\000\000\000\000\000\000" # Uses: 217
"\000\000\000\000\000\000\000\000\000\000\001\005\005\005\005\005\005\005\005\000\000\000\000\000\000\000\000\000\000\000\000\000\005\004\000\000\000\000\000\000\000\000\005\005\005\000\000\032" # Uses: 182
"\000\000\000\000\013" # Uses: 211
"1\000" # Uses: 208
"\377\377\377\377\377\377\377\003" # Uses: 227
"S\000" # Uses: 179
"\000\000\000\000\000\007u)" # Uses: 171
"\377\002" # Uses: 180
"\005UUUUUUU" # Uses: 167
"\001\000\000\000\000\000\000\016" # Uses: 180
"\036\325\001\000\000\000\000\000" # Uses: 148
"Q\000" # Uses: 156
"\001\177" # Uses: 160
"\013\000\000\000\000\000\000\005\000\000\000" # Uses: 140
"\005\005\373\263\035" # Uses: 145
"\020\000" # Uses: 160
"\004c\005\377\377" # Uses: 154
"Z\000" # Uses: 146
"\005\005\005\212E" # Uses: 126
"\000\000\000\000\000\000\000\013" # Uses: 117
"\005\005\0051\005" # Uses: 84
"\000\001" # Uses: 86
"\216o\334\023\000\000\000\000" # Uses: 88
"W\005\005\005\005" # Uses: 79
"\000\000\000\200" # Uses: 89
"\001\000\000\000\000\000\030\000" # Uses: 58
"\000\000\000\020" # Uses: 46
"\030\000\000\000\000\000\000\000" # Uses: 46
"\001\000\000\000\000\034\335\276" # Uses: 61
"f\000\000\000" # Uses: 37
"\000\000\000\000\000\377\377\377\001\005\005\005\005\005\005\005\005\000\000\000\000\000\000(\020\377\007\001\003g\010\000\000\000\000\000\000\000\000\000\005\005\005\000\000\032\000\000" # Uses: 47
"\001\011" # Uses: 52
"\377\377\377\377\377\377\377\006" # Uses: 43
"\001\000\000\000\000\000\000\012" # Uses: 25
"\000\200" # Uses: 28
"\001\000\000\000\000\000\000\006" # Uses: 16
"\005\005\377\221\377" # Uses: 20
"\003\260" # Uses: 9
"\000\000\000\000\000\000\014\000" # Uses: 12
"mepl.com\003\005hutps\002\001/\011\037mozilla/6.0 1x(\264;\240linux x8p\001\000\001/\011\037mozilla/5.0" # Uses: 4
###### End of recommended dictionary. ######
Done 1535502 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.lugW8XMK4U corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.MbX3fISvyd corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\376\301" # Uses: 995
"\377\377\377\377\377\377\3771" # Uses: 986
"\001\000\000\000\000\000\000x" # Uses: 990
"\007\000\000\000\000\000\000\000" # Uses: 1000
"T\002\000\000\000\000\000\000" # Uses: 994
"\261\016" # Uses: 985
"\377\377\377\377\377\377\377\377" # Uses: 948
"g\000\000\000\000\000\000\000" # Uses: 931
"\001\000\000\232" # Uses: 876
"\001\000\002\256" # Uses: 941
"\001\000\000\004" # Uses: 860
"\370\000\000\000\000\000\000\000" # Uses: 848
"%\010" # Uses: 858
":\216\004\000\000\000\000\000" # Uses: 837
"\000\000\000\000\000\000\000b" # Uses: 858
"\025\002" # Uses: 830
"\005\000\000\000" # Uses: 846
"r\376L\000" # Uses: 834
"i\000\000\000\000\000\000\000" # Uses: 767
"\001\000\000\000\000\000\014#" # Uses: 769
"\000\000\014+" # Uses: 731
"\333\000" # Uses: 729
"\020\377\377\377\377\377\377\377" # Uses: 772
"\000\000\000\000\000\000\000 " # Uses: 750
"\001@\023\305" # Uses: 752
"\011\252\252\252\252\252\252\252" # Uses: 734
"\001\000\000\000\000\000\000\000" # Uses: 694
"\000\000\000\000\000\000\000W" # Uses: 698
"\003\000\000\000\000\000\000\000" # Uses: 739
"\263\001" # Uses: 659
"\001\000\000\000\000\000\000\010" # Uses: 676
"\000\006" # Uses: 619
"\016\302" # Uses: 661
"\377fe\331" # Uses: 623
"\006\003\000\000\000\000\000\000" # Uses: 625
"\010\376" # Uses: 567
"\012\000\000\000" # Uses: 593
"\371\001" # Uses: 612
"\000\000*\247\217g\270\321" # Uses: 624
"6\001\000\000\000\000\000\000" # Uses: 572
"\237\000\000\000\000\000\000\000" # Uses: 560
"\334\001" # Uses: 480
"\360/\000\000" # Uses: 509
"v\377\377\000" # Uses: 466
"\222\004" # Uses: 464
"\210\003\004\000" # Uses: 461
"\012\265" # Uses: 414
"\000\000\000\000\000\000\000\007" # Uses: 388
"\224\000" # Uses: 404
"\000\202" # Uses: 394
"\377)\370\021" # Uses: 392
"\002\000\000\000\000\000\000\000" # Uses: 367
"\347\375\377\000" # Uses: 382
"\375\001\000\000" # Uses: 349
"\000\000\000\000\000\000\002\346" # Uses: 325
"\010\000\000\000\000\000\000\000" # Uses: 311
"\377\377\377\377\377\377\000f" # Uses: 308
"\253\376\033\000" # Uses: 318
"\377\377" # Uses: 288
"\332\021\022\000" # Uses: 287
"\377nq\301" # Uses: 286
"\017\000\000\000\000\000\000\000" # Uses: 244
">=>\000" # Uses: 251
"b:" # Uses: 215
"\000\007" # Uses: 201
"\000\000\000\000\000\000\000\005" # Uses: 215
"\000\023\377\371" # Uses: 183
"\026\000\000\000\000\000\000\000" # Uses: 188
"\364(\000\000" # Uses: 153
"\0102" # Uses: 164
"F\373" # Uses: 74
"\030\000\000\000" # Uses: 91
"\001\011\002\260" # Uses: 48
"#\002\000\000" # Uses: 40
"\377\377\377\377\377\377\015\320" # Uses: 38
"3\000\000\000\000\000\000\000" # Uses: 13
"\\45\000" # Uses: 11
"\001\000\000\000\000\000\000\250" # Uses: 0
###### End of recommended dictionary. ######
Done 1794271 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.MbX3fISvyd corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.VTPqJ8793z corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\023" # Uses: 551
"\000\000\000\011" # Uses: 560
"2\000\000\000\000\000\000\000" # Uses: 539
"\022\011" # Uses: 516
"\0005" # Uses: 490
"\001\247" # Uses: 510
"\001\000\000\000\000\000\000\026" # Uses: 510
"\001\000\000\000\000\000\000\017" # Uses: 482
"\202\011" # Uses: 466
"\377\037" # Uses: 522
"\000\000\003\271" # Uses: 468
"I\001\000\000\000\000\000\000" # Uses: 483
"\000\000\000\000\000\000\000D" # Uses: 481
"\000\000\000\000\000\000\000 " # Uses: 421
"\012\344" # Uses: 500
"\001\377" # Uses: 437
"\000\000" # Uses: 421
"\377\377\377\004" # Uses: 421
"\264\004\000\000" # Uses: 427
"o\025\000\000" # Uses: 446
"\024\000" # Uses: 450
"\021\000\000\000" # Uses: 362
";\303" # Uses: 396
"\377\377\377\377\377\377\3771" # Uses: 381
"\377\377\377\377\377\377\377\012" # Uses: 327
"\001\000\011\320" # Uses: 383
"\353\010" # Uses: 347
"\001\000\000\000\000\000\000\002" # Uses: 377
"\356\276\255\000" # Uses: 343
"\000\000\000\000\000\000\000\032" # Uses: 329
"\010\202" # Uses: 324
"\000\000\000\000\000\000\000\251" # Uses: 341
"\246\005" # Uses: 334
"\001\000\000\000\000\000\000\015" # Uses: 333
"\323\005\000\000" # Uses: 290
"\000\000\000\003" # Uses: 290
"\001\000\000\000\000\000\000\201" # Uses: 262
"\001\000\000\000\000\000\0008" # Uses: 240
"\267:\000\000" # Uses: 239
"\377\377\377\377\377\377\377G" # Uses: 258
"\207\000\000\000\000\000\000\000" # Uses: 248
"\377\377\005\002" # Uses: 229
"\000\000\006\016" # Uses: 253
"\225\005" # Uses: 244
"\222\001\000\000\000\000\000\000" # Uses: 229
"\000\376" # Uses: 217
"\000\000\000\000\000\000\000r" # Uses: 212
"\000=\000\000" # Uses: 201
"\031\000\000\000\000\000\000\000" # Uses: 184
"8\000" # Uses: 188
"\377\024" # Uses: 186
"\377\377\003p" # Uses: 179
"\023\000\000\000\000\000\000\000" # Uses: 183
"\001\000\000\000\000\000\000\010" # Uses: 178
"\377\377\377\010" # Uses: 150
"\001\000\000\000\000\000\000\020" # Uses: 172
"\004\007" # Uses: 146
"\352?\000\000" # Uses: 170
"\010\000\000\000" # Uses: 137
"\324\000\000\000\000\000\000\000" # Uses: 123
"\0076" # Uses: 138
"\377\000" # Uses: 134
"\001\000\000\000\000\000\000\003" # Uses: 128
"\011\337" # Uses: 121
"\316\011\000\000" # Uses: 97
"\254\252\252\252\252\252\252\002" # Uses: 86
"\301\003" # Uses: 115
"\014\000\000\000" # Uses: 63
"\377\377\377/" # Uses: 57
"\030\000\000\000" # Uses: 62
"I\006\000\000\000\000\000\000" # Uses: 62
"\004\000\000\000" # Uses: 43
"\037\000\000\000\000\000\000\000" # Uses: 35
"\004\000\000\000\000\000\000\000" # Uses: 29
"\001HTT" # Uses: 43
"\276\003\000\000\000\000\000\000" # Uses: 33
"\001\032" # Uses: 36
"\011\377" # Uses: 15
###### End of recommended dictionary. ######
Done 3366517 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.VTPqJ8793z corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.WI4DmbTFoD corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#16777216	pulse  cov: 134 ft: 558 corp: 154/14589b lim: 4096 exec/s: 159783 rss: 42Mb
#16785684	REDUCE cov: 134 ft: 558 corp: 154/14587b lim: 4096 exec/s: 159863 rss: 42Mb L: 286/1388 MS: 4 ChangeByte-ChangeByte-ShuffleBytes-EraseBytes-
#16922170	REDUCE cov: 134 ft: 558 corp: 154/14585b lim: 4096 exec/s: 159643 rss: 42Mb L: 123/1388 MS: 1 EraseBytes-
#17092495	REDUCE cov: 134 ft: 558 corp: 154/14581b lim: 4096 exec/s: 159742 rss: 42Mb L: 404/1388 MS: 5 InsertByte-ChangeByte-CopyPart-CrossOver-EraseBytes-
#17161526	REDUCE cov: 134 ft: 558 corp: 154/14579b lim: 4096 exec/s: 160388 rss: 42Mb L: 93/1388 MS: 1 EraseBytes-
#17249218	REDUCE cov: 134 ft: 558 corp: 154/14578b lim: 4096 exec/s: 159714 rss: 42Mb L: 237/1388 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\200\000\000\000\000"-
#17251245	REDUCE cov: 134 ft: 558 corp: 154/14572b lim: 4096 exec/s: 159733 rss: 42Mb L: 1382/1382 MS: 2 ChangeByte-EraseBytes-
#17295191	REDUCE cov: 134 ft: 558 corp: 154/14566b lim: 4096 exec/s: 160140 rss: 42Mb L: 40/1382 MS: 1 EraseBytes-
#17855456	REDUCE cov: 134 ft: 558 corp: 154/14565b lim: 4096 exec/s: 160859 rss: 42Mb L: 122/1382 MS: 5 ChangeByte-PersAutoDict-ChangeBinInt-ShuffleBytes-EraseBytes- DE: "\024\000\000\000\000\000\000\000"-
#17870198	REDUCE cov: 134 ft: 558 corp: 154/14564b lim: 4096 exec/s: 160992 rss: 42Mb L: 121/1382 MS: 2 InsertByte-EraseBytes-
#17875975	REDUCE cov: 134 ft: 558 corp: 154/14560b lim: 4096 exec/s: 161044 rss: 42Mb L: 301/1382 MS: 2 EraseBytes-CopyPart-
#18060277	REDUCE cov: 134 ft: 558 corp: 154/14559b lim: 4096 exec/s: 161252 rss: 42Mb L: 66/1382 MS: 2 ChangeByte-EraseBytes-
#18067118	REDUCE cov: 134 ft: 558 corp: 154/14557b lim: 4096 exec/s: 161313 rss: 42Mb L: 299/1382 MS: 1 EraseBytes-
#18169097	REDUCE cov: 134 ft: 558 corp: 154/14556b lim: 4096 exec/s: 160788 rss: 42Mb L: 120/1382 MS: 4 ChangeBinInt-ChangeASCIIInt-InsertByte-EraseBytes-
#18199071	REDUCE cov: 134 ft: 559 corp: 155/14686b lim: 4096 exec/s: 161053 rss: 42Mb L: 130/1382 MS: 4 ShuffleBytes-ChangeASCIIInt-CopyPart-CopyPart-
#18216093	REDUCE cov: 134 ft: 559 corp: 155/14634b lim: 4096 exec/s: 161204 rss: 42Mb L: 78/1382 MS: 2 ChangeBinInt-EraseBytes-
#18255900	REDUCE cov: 134 ft: 559 corp: 155/14621b lim: 4096 exec/s: 161556 rss: 42Mb L: 65/1382 MS: 2 ChangeBinInt-EraseBytes-
#18332941	REDUCE cov: 134 ft: 559 corp: 155/14617b lim: 4096 exec/s: 160815 rss: 42Mb L: 1378/1382 MS: 1 EraseBytes-
#18512642	REDUCE cov: 134 ft: 559 corp: 155/14616b lim: 4096 exec/s: 160979 rss: 42Mb L: 66/1382 MS: 1 EraseBytes-
#18598961	REDUCE cov: 134 ft: 559 corp: 155/14603b lim: 4096 exec/s: 161730 rss: 42Mb L: 107/1382 MS: 4 CrossOver-ChangeASCIIInt-PersAutoDict-EraseBytes- DE: "\036\000\000\000\000\000\000\000"-
#18618647	REDUCE cov: 134 ft: 559 corp: 155/14600b lim: 4096 exec/s: 161901 rss: 42Mb L: 104/1382 MS: 1 EraseBytes-
#18621198	REDUCE cov: 134 ft: 559 corp: 155/14592b lim: 4096 exec/s: 160527 rss: 42Mb L: 57/1382 MS: 1 EraseBytes-
#18710612	REDUCE cov: 134 ft: 559 corp: 155/14584b lim: 4096 exec/s: 161298 rss: 42Mb L: 199/1382 MS: 4 ChangeByte-ChangeBinInt-ChangeByte-EraseBytes-
#18730031	REDUCE cov: 134 ft: 559 corp: 155/14583b lim: 4096 exec/s: 161465 rss: 42Mb L: 298/1382 MS: 4 ChangeBit-EraseBytes-InsertByte-CopyPart-
#18837116	REDUCE cov: 134 ft: 559 corp: 155/14582b lim: 4096 exec/s: 161000 rss: 42Mb L: 443/1382 MS: 5 ChangeByte-InsertByte-InsertByte-InsertByte-EraseBytes-
#19015317	REDUCE cov: 134 ft: 559 corp: 155/14581b lim: 4096 exec/s: 161146 rss: 42Mb L: 198/1382 MS: 1 EraseBytes-
#19174565	REDUCE cov: 134 ft: 559 corp: 155/14573b lim: 4096 exec/s: 161130 rss: 42Mb L: 221/1382 MS: 3 ChangeBinInt-ChangeBinInt-EraseBytes-
#19264197	REDUCE cov: 134 ft: 559 corp: 155/14571b lim: 4096 exec/s: 161884 rss: 42Mb L: 51/1382 MS: 2 ChangeByte-EraseBytes-
#19266293	REDUCE cov: 134 ft: 559 corp: 155/14568b lim: 4096 exec/s: 161901 rss: 42Mb L: 54/1382 MS: 1 EraseBytes-
#19276249	REDUCE cov: 134 ft: 559 corp: 155/14566b lim: 4096 exec/s: 161985 rss: 42Mb L: 112/1382 MS: 1 EraseBytes-
#19395517	REDUCE cov: 134 ft: 559 corp: 155/14564b lim: 4096 exec/s: 161629 rss: 42Mb L: 102/1382 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#19495472	DONE   cov: 134 ft: 559 corp: 155/14564b lim: 4096 exec/s: 161119 rss: 42Mb
###### Recommended dictionary. ######
"\0006\000\000\000\000\000\000" # Uses: 42209
"\001\000\000\000" # Uses: 43908
"\026\000\000\000\000\000\000\000" # Uses: 42121
"\000\000\000\000\000\000\000\023" # Uses: 42904
"\014\000" # Uses: 44013
"\377\377\377\377\377\377\377\377" # Uses: 42179
"\000\036" # Uses: 44419
"\000\000\000\000\000\000\000\035" # Uses: 42222
"\033\000\000\000" # Uses: 43732
"\014\000\000\000" # Uses: 43751
"\377\377\377\001" # Uses: 44007
"\021\000\000\000\000\000\000\000" # Uses: 41873
"\000\000\000\000" # Uses: 43712
"\001\000\000\000\000\000\000," # Uses: 41965
"\000\020" # Uses: 43745
"\013\000\000\000\000\000\000\000" # Uses: 41991
"\377\377\377\377\377\377\377\007" # Uses: 42076
"\377\377\377\211" # Uses: 43354
"\000\000\000\000\000\000\000\000" # Uses: 41872
"T\001\000\000\000\000\000\000" # Uses: 41787
"\023\000\000\000\000\000\000\000" # Uses: 41493
"\001\000\000\000\000\000\000\000" # Uses: 41736
"J\000" # Uses: 43354
"\000\000\000\200\000\000\000\000" # Uses: 41491
"\001\000\000\011" # Uses: 42618
"\006\377\377\377\377\377\377\377" # Uses: 40519
"\035\003" # Uses: 41767
"\377\377" # Uses: 42025
"\001&" # Uses: 41893
"\000\000\000\000\000\000\000\001" # Uses: 39768
"X\000\000\000" # Uses: 40595
"\300\376\377\377" # Uses: 39599
"\015\000" # Uses: 40246
"\003\000" # Uses: 39991
"\006\000\000\000\000\000\000\000" # Uses: 38181
"\000\012" # Uses: 38558
"\024\000\000\000\000\000\000\000" # Uses: 35532
"\036\000\000\000\000\000\000\000" # Uses: 35059
"\012\002\000\000\000\000\000\000" # Uses: 30574
"\005\000" # Uses: 28119
"\001\022" # Uses: 24545
"\001^" # Uses: 18325
"\012\000\000\000" # Uses: 10036
"\205\005\000\000\000\000\000\000" # Uses: 9351
"\000\000\000\000\000\000\000\006" # Uses: 6406
###### End of recommended dictionary. ######
Done 19495472 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.WI4DmbTFoD corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.oubvmUU19W corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"r-encodin$g" # Uses: 350
"\264\003\236\216" # Uses: 366
"s10o" # Uses: 346
"\0148" # Uses: 374
"content-len" # Uses: 324
"\006UUUUUUU" # Uses: 324
"\377\377\377\377\377\377\377\007" # Uses: 340
"uthenvkc" # Uses: 330
"r-" # Uses: 324
"proxy-authate" # Uses: 319
"0\001" # Uses: 334
"\377\377\377\011" # Uses: 312
"\001\012" # Uses: 340
"\013\252\252\252\252\252\252\252" # Uses: 271
"\004\000\000\000" # Uses: 313
"pr-oxyauthenticat" # Uses: 300
"\377\377\377\377\377\377\377\021" # Uses: 336
"\377\377\377\002" # Uses: 326
"\235\377\377\377" # Uses: 286
"\007\000\000\000" # Uses: 300
"set*onre" # Uses: 317
"-auth!nvkc" # Uses: 270
"co-cookie" # Uses: 291
"cod" # Uses: 291
"\200\377\377\377" # Uses: 261
"\232\376\377\377" # Uses: 297
"\001\000\000\000\000\000\000\035" # Uses: 272
"sec" # Uses: 292
"2\001" # Uses: 266
"kt\357O" # Uses: 259
"set" # Uses: 239
"\200\377\377\377\377\377\377\370" # Uses: 236
"\377\377\377\377\377\377\377\015" # Uses: 214
"tkansfer-en" # Uses: 239
"set-cooki" # Uses: 262
"\242\000\000\000" # Uses: 213
"tod" # Uses: 280
"co-cook" # Uses: 206
"cont" # Uses: 217
"\376\377\376\216" # Uses: 198
"\000\000\000\007" # Uses: 199
"\016\000\000\000\000\000\000\000" # Uses: 206
"transfer" # Uses: 209
"stk`1tttps" # Uses: 216
"sod" # Uses: 214
"\001\007" # Uses: 189
"tra" # Uses: 197
"0set" # Uses: 182
"\376\377\377\361" # Uses: 181
"\010\000" # Uses: 175
"\002\227" # Uses: 183
"q\000\000\000" # Uses: 168
"\377\377\377\000" # Uses: 166
"-azthenvkcatet-" # Uses: 152
"t-co" # Uses: 147
"\001\000\000\000\000\000\000\022" # Uses: 153
"\006\000\000\000" # Uses: 167
"transfer-enproxy-a" # Uses: 99
"sodin$g" # Uses: 113
"codfn$g" # Uses: 89
"\377\006" # Uses: 111
"\377\016" # Uses: 83
"\376\377\376\233" # Uses: 78
"r-encodinn$" # Uses: 72
"go" # Uses: 70
"diet" # Uses: 74
"s\000\000\000" # Uses: 89
"content-lengtj" # Uses: 81
"\013\000\000\000\000\000\000\000" # Uses: 68
"\377\003" # Uses: 66
"\026\200\320," # Uses: 72
"\377\377\377\377\377\377\377\034" # Uses: 45
"\036\000\000\000\000\000\000\000" # Uses: 27
"so" # Uses: 26
"\000\000\000\000\000\000\003\006" # Uses: 29
"\016\000\000\000" # Uses: 23
"\003\000\000\000" # Uses: 11
"c-cookie" # Uses: 7
###### End of recommended dictionary. ######
Done 1592865 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.oubvmUU19W corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.yqD2MFl379 corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\004" # Uses: 2042
"caPHTYP/T1\325.1 301 Mo/1.1vved" # Uses: 1868
"\377\377\377\377\377\377\377\017" # Uses: 1960
"\000\000\000\000\000\000\000\026" # Uses: 1856
"\000\2135\234" # Uses: 1847
"[\274" # Uses: 1860
"6n\252\262" # Uses: 1835
"\001\000\000\001" # Uses: 1691
"0\001" # Uses: 1733
"\001\000\001J" # Uses: 1777
"e]" # Uses: 1805
"httTP/1.1 301 Mo\374ved" # Uses: 1601
"\377\377\377\377\377\377\377l" # Uses: 1754
"\000\000\000\000\000\000\000\024" # Uses: 1639
"http://foo/bar?key=\344\366\374" # Uses: 1619
"\365\316}\005" # Uses: 1624
"\006}\316\365" # Uses: 1575
"\377\377\377\377\377\377\377\330" # Uses: 1566
"caPHTTT/T1\325.1 301 Mo/1.1vved" # Uses: 1493
"\0344\372K" # Uses: 1571
"http://foo/ba 301Moved" # Uses: 1508
"-ata" # Uses: 1614
"\030U(\026" # Uses: 1615
"\377\377\377\377\377\377\377\357" # Uses: 1503
"\216\002\000\000\000\000\000\000" # Uses: 1508
"&\274\206\252" # Uses: 1544
"httTP/1.1 301 Moved" # Uses: 1431
"http://foo/ba#?key=\344\366\374" # Uses: 1517
"\003\377\377\377\377\377\377\377" # Uses: 1497
"_\007" # Uses: 1528
"\001\000\000\003" # Uses: 1416
"/ved" # Uses: 1385
"\377\377\002r" # Uses: 1463
"cat" # Uses: 1408
"-avi" # Uses: 1360
"-qti" # Uses: 1333
"\377\377\377\377\377\377\377\016" # Uses: 1303
"\377\377\377\377\377\377\377\005" # Uses: 1252
"\003\000\000\000" # Uses: 1261
"ed:" # Uses: 1217
"\350. T" # Uses: 1243
"h/1.1 301 Movo?key=\344\366\374" # Uses: 1166
"\246\000\000\000\000\000\000\000" # Uses: 1169
"\0260" # Uses: 1146
"\001\015j\254" # Uses: 1132
"\323\307\307\3172160" # Uses: 1113
"\0014" # Uses: 1114
"111C" # Uses: 1132
"\377\377\377\377\377\377\004\272" # Uses: 1012
"3\013" # Uses: 1013
"\001\000\000\000\000\000\000k" # Uses: 1035
"po/ont" # Uses: 956
"-883219301688169301" # Uses: 904
"\377\377\377\377\377\377\004K" # Uses: 930
"111l" # Uses: 941
"1111." # Uses: 759
"XJa6" # Uses: 762
"200HTH" # Uses: 792
"P!_\027" # Uses: 754
"\377\377\377\377\377\377\377\015" # Uses: 678
"c:" # Uses: 718
"3\373^8" # Uses: 613
"5\001\000\000" # Uses: 509
"\001\000\000\000\000\000\004\026" # Uses: 531
"0000000000000000371244346759nt-Le~on" # Uses: 402
"http:///fb%oro?key=\344\366\374" # Uses: 356
"\202\001" # Uses: 312
"!\261" # Uses: 316
"%0" # Uses: 265
"-88'06 0" # Uses: 183
"http:///fb^oro?key=\344\366\374" # Uses: 153
"\377\377\377\377\377\377\377\275" # Uses: 156
"\377\377\377\023" # Uses: 152
"\377\377\377\377\377\377\377\010" # Uses: 124
"?  O" # Uses: 104
"\013\013o" # Uses: 106
"\377\377\377\377\377\377\377%" # Uses: 108
"\013\011\011$\011:" # Uses: 81
###### End of recommended dictionary. ######
Done 3912097 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.yqD2MFl379 corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.WYifF4IIco corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"J\036\223\273" # Uses: 1081
"\260\342\012\215" # Uses: 1084
"\323\205\216\350" # Uses: 1022
"\252\036\334\035" # Uses: 1038
"\002\000" # Uses: 1047
"\001\000\000\000\000\000\004," # Uses: 1010
"\377\377\377\377\377\377\377\037" # Uses: 1001
"Q\000\000\000\000\000\000\000" # Uses: 1008
"98" # Uses: 1051
"08" # Uses: 997
"\000\000\000\000\000\000\000\000" # Uses: 975
"\023\000\000\000\000\000\000\000" # Uses: 954
"\377\377\376\216" # Uses: 870
"26" # Uses: 925
"\001\000\000\000\000\000\001t" # Uses: 912
"\244\222\213\025" # Uses: 806
"\253\252\252\252\252\252\252\012" # Uses: 882
"\377\005" # Uses: 848
"\001\000\000\000\000\000\000\012" # Uses: 746
"\235\377\377\377" # Uses: 733
"9\351" # Uses: 735
"\227\212]\261" # Uses: 739
"\177\000\000\000\000\000\000\000" # Uses: 777
"59" # Uses: 681
"4\370\345\332" # Uses: 678
"\2139" # Uses: 655
"99ntent-Length: 99" # Uses: 620
"\377\377\377\377\377\377\377\177" # Uses: 643
"v\030\334\276" # Uses: 661
"\377\377\377\377\377\377\377\274" # Uses: 588
"\010\367\265\025" # Uses: 635
"16" # Uses: 629
"9\214" # Uses: 595
"\377\377\377\377\377\377\000A" # Uses: 595
"\004\000\000\000" # Uses: 567
"09" # Uses: 585
"34" # Uses: 500
".9" # Uses: 512
"\377\377\377\377\377\377\377s" # Uses: 501
"\377\377\377\006" # Uses: 530
"\002\000\000\000" # Uses: 524
"9\321" # Uses: 493
"\001\000" # Uses: 475
"40" # Uses: 401
"\377\377\377\005" # Uses: 325
"0o  C..1 02uf\364\317" # Uses: 293
"\377\377\377\377\377\377\377\006" # Uses: 325
"\3751\374I" # Uses: 344
"92" # Uses: 304
"\251\003\000\000\000\000\000\000" # Uses: 312
"P\370\362\016" # Uses: 295
"23" # Uses: 241
"96" # Uses: 268
"\3519" # Uses: 252
"\026\006[~" # Uses: 240
"0 Co.\302.1 02uf\364\317" # Uses: 191
"\000\000\000\000\000\000\000\002" # Uses: 208
"\260\377\377\377" # Uses: 214
"\233\001\000\000\000\000\000\000" # Uses: 202
"\325\301,7" # Uses: 173
"\001\010" # Uses: 161
"\000\000\000\000\000\000@\000" # Uses: 149
"\0301" # Uses: 172
"\377\377\377\022" # Uses: 162
"0 :o..1 02u)f\364\317" # Uses: 137
"\332\031[%" # Uses: 134
"\002\243\360j" # Uses: 128
"\3039" # Uses: 126
"\377\377\377\377\377\377\377\016" # Uses: 114
"\377\377\377" # Uses: 115
",3\204)" # Uses: 101
"\233\377\377\377" # Uses: 102
"\001\000\000\000\000\000\000\003" # Uses: 67
"\377\377\377\377\377\377\377\374" # Uses: 62
"\264\014\177\344" # Uses: 46
"\3029" # Uses: 47
"\226\310R\306" # Uses: 36
"q\037\033\026" # Uses: 40
###### End of recommended dictionary. ######
Done 2437989 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.WYifF4IIco corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.wZWVMOFle9 corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
#54416759	REDUCE cov: 351 ft: 1207 corp: 329/23Kb lim: 4096 exec/s: 473189 rss: 42Mb L: 212/535 MS: 1 EraseBytes-
#55536916	REDUCE cov: 351 ft: 1207 corp: 329/23Kb lim: 4096 exec/s: 474674 rss: 42Mb L: 94/535 MS: 2 ChangeByte-EraseBytes-
#55580897	REDUCE cov: 351 ft: 1207 corp: 329/23Kb lim: 4096 exec/s: 471024 rss: 42Mb L: 64/535 MS: 1 EraseBytes-
#56638578	REDUCE cov: 351 ft: 1207 corp: 329/23Kb lim: 4096 exec/s: 471988 rss: 42Mb L: 38/535 MS: 1 EraseBytes-
#56973480	REDUCE cov: 351 ft: 1207 corp: 329/23Kb lim: 4096 exec/s: 474779 rss: 42Mb L: 147/535 MS: 2 ChangeByte-EraseBytes-
#57065020	DONE   cov: 351 ft: 1207 corp: 329/23Kb lim: 4096 exec/s: 471611 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\004" # Uses: 80260
"\001\000\000\000" # Uses: 80832
"\002\000\000\000\000\000\000\000" # Uses: 79951
"\377\377" # Uses: 81000
"\000\000\000\000" # Uses: 80907
"\001\000\000\000\000\000\000R" # Uses: 79802
"\001\000" # Uses: 81435
"\377\377\377\377\377\377\377\377" # Uses: 80551
"\001\000\000\000\000\000\000\000" # Uses: 80443
"\017\000\000\000\000\000\000\000" # Uses: 80314
"\001\000\000\000\000\000\244\225" # Uses: 80114
"\006\000\000\000\000\000\000\000" # Uses: 79890
"\000\000\000\000\000\000\000\010" # Uses: 79826
"M\000\000\000\000\000\000\000" # Uses: 80084
"\000\000\000\000\000\000\000<" # Uses: 79960
"\377\377\377\377\377\377\377\237" # Uses: 79492
"\377\377\377\377\377\377\377\007" # Uses: 79634
"\001\000\000\000\000\000\000\010" # Uses: 79899
"\377\377\377\377" # Uses: 80542
"\000\000\000\000\000\000\000\004" # Uses: 79507
"\000\000" # Uses: 80376
"\001\000\000\000\000\000\000\005" # Uses: 79816
"\000\003" # Uses: 79959
"(\000\000\000\000\000\000\000" # Uses: 79116
"\001\000\000\000\000\000\0003" # Uses: 79279
"\007\000\000\000\000\000\000\000" # Uses: 79454
"\004\000\000\000\000\000\000\000" # Uses: 79302
"\"\000\000\000\000\000\000\000" # Uses: 79261
"\001\000\000\000\000\000\000\014" # Uses: 78312
"chromium.org" # Uses: 75536
"\377\377\377\377\377\377\377\024" # Uses: 78192
"\001Z" # Uses: 78973
"\006\000" # Uses: 78673
"\023\000" # Uses: 79122
"\000\000\000\000\000\000\000t" # Uses: 77451
"*\000\000\000\000\000\000\000" # Uses: 78029
"\000\000\000\000\000\000\000\000" # Uses: 77618
"\001\000\000\005" # Uses: 77899
"\034\000\000\000\000\000\000\000" # Uses: 77326
"M\000\000\000" # Uses: 77335
"chrom\377um.org" # Uses: 73947
"\017oo" # Uses: 76854
"bau" # Uses: 76937
"bar" # Uses: 76633
"\377\377\377\345" # Uses: 76744
"\000\000\000\000\000\000\000;" # Uses: 76275
"\377\377\377\311" # Uses: 75782
"\000\000\000\232" # Uses: 75946
"\014\000\000\000\000\000\000\000" # Uses: 75312
"chromjum.org" # Uses: 71826
"chromi\360m.org" # Uses: 70112
"fou" # Uses: 72438
"\000\000\000\000\000\000\000\021" # Uses: 71728
"?ar" # Uses: 72666
"'\000" # Uses: 71305
"\377\377\377\324" # Uses: 70699
"\362\377\377\377" # Uses: 69520
"ch-omium.org" # Uses: 63436
"\377\377\377\270" # Uses: 66194
"\022\000\000\000\000\000\000\000" # Uses: 63613
"\377\007" # Uses: 62376
".\000\000\000" # Uses: 61922
"\005\000\000\000\000\000\000\000" # Uses: 60747
"\001\000\000\000\000\000\000\024" # Uses: 58117
"\377\377\377\375" # Uses: 57752
"\377\377\377\377\377\377\377\017" # Uses: 57516
"\377\377\377\377\377\377\377\376" # Uses: 55214
"\000\000\000\365" # Uses: 50013
"b\000" # Uses: 21405
"\001\000\000\000\000\000\000\001" # Uses: 13514
"\376\377\377\267" # Uses: 11058
###### End of recommended dictionary. ######
Done 57065020 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.wZWVMOFle9 corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.12ycIZN4cD corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"Ver" # Uses: 1348
"Ven" # Uses: 1316
"\377\377\377'" # Uses: 1307
"U\001\000\000" # Uses: 1278
"Ve\357\277\275rsioz" # Uses: 1212
"{\000\000\000\000\000\000\000" # Uses: 1235
"(\000\000\000\000\000\000\000" # Uses: 1176
"\357\277\275\357\277\275\357" # Uses: 1200
"Ve\357\277\275rsiozo" # Uses: 1189
"\000\000\000\000\000\000\000\016" # Uses: 1195
"Seq" # Uses: 1250
"Sequy1e" # Uses: 1131
"\014\314\314\313" # Uses: 1217
"Versioz" # Uses: 1182
"\000\000%O" # Uses: 1199
"9\000\000\000\000\000\000\000" # Uses: 1126
"\377\377\377\377\377\377\377\023" # Uses: 1194
"nu, -ioz" # Uses: 1154
"Sece" # Uses: 1186
"Sersiozn" # Uses: 1067
"\377\377" # Uses: 1156
"Sequypes" # Uses: 1077
"\357\277\275\357\277\275Sequ" # Uses: 995
"NotAfdSequy1e" # Uses: 1043
"\000\000\000\000\000\000\000\002" # Uses: 1070
"\376\377\377\205" # Uses: 1102
"\261\005\000\000" # Uses: 977
"pType" # Uses: 1024
"\377\377\377\377\377\377\3774" # Uses: 1003
"\377\377\377\377\377\377\377\022" # Uses: 891
"\001\001\000\000\000\000\000\000" # Uses: 969
"\377\377\377\377\377\377\377'" # Uses: 947
"\357\277\275\357\277" # Uses: 948
"\364\377\377\377" # Uses: 1016
"+\000\000\000\000\000\000\000" # Uses: 931
"\001\000\000\022" # Uses: 935
"\357\277\275\357\277\275\357\277\275\357\277\275S&" # Uses: 829
"\000\000\000\000\000\000\000\003" # Uses: 861
"8\000\000\000\000\000\000\000" # Uses: 887
"\357\277\275\357\277\275quype" # Uses: 769
"\001\000\000\000\000\000\000\001" # Uses: 838
"\016\000\000\000\000\000\000\000" # Uses: 844
"\001\000\000\033" # Uses: 886
"\357\277\275\357\277\275\357\277\275\357\277\275Se[158203" # Uses: 700
"#w\2125\000\000\000\000" # Uses: 791
"\357\277\275\357\277\275\357\277\275\357\277\275[equyp\357\277\275\357\277\275\357\277\275\357" # Uses: 729
"n0ull" # Uses: 804
"NotAfdSI" # Uses: 778
"\001\000\000\000\000\007\0230" # Uses: 771
"\225\000\000\000\000\000\000\000" # Uses: 708
"\001\000\000\000\000\000\000\013" # Uses: 679
"Versite" # Uses: 738
"nu, -iozf" # Uses: 614
"!\231\300\034\000*\000\000" # Uses: 625
"\274\000\000\000\000\000\000\000" # Uses: 535
"\032\000\000\000\000\000\000\000" # Uses: 550
"ype" # Uses: 588
"Sequypesiozf" # Uses: 529
"messa" # Uses: 553
"f\377\377\377" # Uses: 540
"Versiotr" # Uses: 497
"_\000\000\000" # Uses: 511
"\377\000\000\000\000\000\000\000" # Uses: 458
"\001\000\001\303" # Uses: 453
"\242\000\000\000" # Uses: 482
"\001\000\000\002" # Uses: 471
"\344\377\377\377" # Uses: 385
"NotAfder" # Uses: 288
"\000\000\000\000\000\000\000(" # Uses: 205
"\377\377\377\177\000\000\000\000" # Uses: 202
"\377\377\377\224" # Uses: 124
"\021\000" # Uses: 122
"Sequy" # Uses: 111
"Versioznyp" # Uses: 62
"Versiotrez" # Uses: 30
"V\357\277\275ntType\357\277" # Uses: 15
"Vence" # Uses: 16
"Versiozer" # Uses: 11
###### End of recommended dictionary. ######
Done 5113280 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.12ycIZN4cD corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.wvoG5h4O2G corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#330634	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4074 exec/s: 82658 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#335776	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 83944 rss: 42Mb L: 522/1600 MS: 2 InsertRepeatedBytes-EraseBytes-
#347115	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 69423 rss: 42Mb L: 516/1600 MS: 4 CopyPart-ChangeByte-ChangeBit-EraseBytes-
#354707	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 70941 rss: 42Mb L: 514/1600 MS: 2 ChangeBit-EraseBytes-
#355483	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 71096 rss: 42Mb L: 546/1600 MS: 1 EraseBytes-
#365020	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 73004 rss: 42Mb L: 116/1600 MS: 2 ChangeBinInt-EraseBytes-
#376576	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 75315 rss: 42Mb L: 97/1600 MS: 1 EraseBytes-
#397906	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 79581 rss: 42Mb L: 112/1600 MS: 5 CopyPart-ChangeBinInt-EraseBytes-PersAutoDict-EraseBytes- DE: "\301\000\000\000\000\000\000\000"-
#447883	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 74647 rss: 42Mb L: 512/1600 MS: 2 CrossOver-EraseBytes-
#457499	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 76249 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#496857	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 70979 rss: 42Mb L: 98/1600 MS: 3 ShuffleBytes-InsertRepeatedBytes-EraseBytes-
#524288	pulse  cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 74898 rss: 42Mb
#535258	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 76465 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#567229	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 70903 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#569730	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 71216 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#581898	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 72737 rss: 42Mb L: 96/1600 MS: 3 ChangeByte-EraseBytes-CopyPart-
#664356	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 73817 rss: 42Mb L: 96/1600 MS: 3 ChangeBinInt-EraseBytes-InsertByte-
#710969	REDUCE cov: 187 ft: 587 corp: 86/24Kb lim: 4096 exec/s: 71096 rss: 42Mb L: 288/1600 MS: 3 EraseBytes-InsertRepeatedBytes-InsertRepeatedBytes-
#733146	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 66649 rss: 42Mb L: 96/1600 MS: 2 CMP-CMP- DE: "\007\000\000\000"-"\010\000\000\000\000\000\000\000"-
#802605	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 66883 rss: 42Mb L: 145/1600 MS: 4 ChangeBinInt-CrossOver-EraseBytes-InsertByte-
#804383	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 67031 rss: 42Mb L: 135/1600 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#807411	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 67284 rss: 42Mb L: 121/1600 MS: 3 ChangeBit-InsertRepeatedBytes-EraseBytes-
#808048	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 67337 rss: 42Mb L: 115/1600 MS: 2 InsertByte-EraseBytes-
#813131	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 67760 rss: 42Mb L: 102/1600 MS: 3 ChangeBit-InsertRepeatedBytes-EraseBytes-
#814263	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 67855 rss: 42Mb L: 100/1600 MS: 2 ShuffleBytes-EraseBytes-
#816374	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 68031 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#818699	REDUCE cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 68224 rss: 42Mb L: 640/1600 MS: 5 CrossOver-EraseBytes-CopyPart-EraseBytes-CopyPart-
#1048576	pulse  cov: 187 ft: 588 corp: 87/24Kb lim: 4096 exec/s: 65536 rss: 42Mb
#1236846	REDUCE cov: 187 ft: 588 corp: 87/23Kb lim: 4096 exec/s: 65097 rss: 42Mb L: 106/1600 MS: 2 EraseBytes-ChangeBinInt-
#1247976	REDUCE cov: 187 ft: 588 corp: 87/23Kb lim: 4096 exec/s: 65682 rss: 42Mb L: 96/1600 MS: 5 CopyPart-CopyPart-InsertRepeatedBytes-EraseBytes-PersAutoDict- DE: "\006\000\000\000\000\000\000\000"-
#1337597	REDUCE cov: 187 ft: 588 corp: 87/23Kb lim: 4096 exec/s: 63695 rss: 42Mb L: 1287/1600 MS: 1 EraseBytes-
#1493323	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 64927 rss: 42Mb L: 96/1600 MS: 1 ChangeByte-
#1674822	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 62030 rss: 42Mb L: 1382/1600 MS: 4 ChangeBit-EraseBytes-InsertRepeatedBytes-CopyPart-
#2097152	pulse  cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 61680 rss: 42Mb
#2264092	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 61191 rss: 42Mb L: 1380/1600 MS: 5 ChangeBit-PersAutoDict-ShuffleBytes-EraseBytes-CrossOver- DE: "\000\000"-
#2575588	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 59897 rss: 42Mb L: 1282/1600 MS: 1 EraseBytes-
#2734892	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 59454 rss: 42Mb L: 1378/1600 MS: 4 CrossOver-InsertByte-PersAutoDict-PersAutoDict- DE: "\001\000\000\000\000\000\000\004"-"\006\000\000\000\000\000\000\000"-
#3246970	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 57981 rss: 42Mb L: 174/1600 MS: 3 EraseBytes-ChangeBinInt-CrossOver-
#3274042	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 58465 rss: 42Mb L: 164/1600 MS: 2 ChangeASCIIInt-EraseBytes-
#3311393	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 58094 rss: 42Mb L: 162/1600 MS: 1 EraseBytes-
#3681131	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 57517 rss: 42Mb L: 161/1600 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#4194304	pulse  cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 57456 rss: 42Mb
#4519465	REDUCE cov: 187 ft: 589 corp: 88/24Kb lim: 4096 exec/s: 57208 rss: 42Mb L: 1376/1600 MS: 4 PersAutoDict-CrossOver-ChangeByte-EraseBytes- DE: "\000\000\000\000\000\000\000 "-
#4561587	NEW    cov: 187 ft: 590 corp: 89/24Kb lim: 4096 exec/s: 57741 rss: 42Mb L: 864/1600 MS: 2 ShuffleBytes-CMP- DE: "\377\377\377\377"-
#5348984	REDUCE cov: 187 ft: 590 corp: 89/24Kb lim: 4096 exec/s: 56904 rss: 42Mb L: 129/1600 MS: 2 EraseBytes-ChangeBit-
#5395297	REDUCE cov: 187 ft: 590 corp: 89/24Kb lim: 4096 exec/s: 56792 rss: 42Mb L: 128/1600 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#6729037	DONE   cov: 187 ft: 590 corp: 89/24Kb lim: 4096 exec/s: 55611 rss: 42Mb
###### Recommended dictionary. ######
"\010\000\000\000" # Uses: 20535
"gtuA" # Uses: 20410
"\001\000\000\000\000\000\000Q" # Uses: 20326
"\000\000\000\000\000\000\000`" # Uses: 20517
"\377\377\377\377" # Uses: 20118
"\006\000\000\000\000\000\000\000" # Uses: 20113
"\000\000\000\000\000\000\000\007" # Uses: 20473
"\377\377" # Uses: 20369
"\001\000\000\000\000\000\000\020" # Uses: 20157
"\031\000" # Uses: 20283
"\335\000\000\000\000\000\000\000" # Uses: 20252
"\001\000\000\000" # Uses: 20378
"\001\000\000\000\000\000\000\000" # Uses: 20317
"\001\000\000\000\000\000\000\004" # Uses: 20369
"\005UUUUUUV" # Uses: 20066
"\004\000\000\000\000\000\000\000" # Uses: 20333
"\001\000" # Uses: 20427
"\000\000\000\000\000\000\000\361" # Uses: 20490
"\377\377\377\377\377\377\376\376" # Uses: 20195
"\001\000\000\001" # Uses: 20254
"\000\000" # Uses: 20310
"\377\377\377\377\377\377\377\002" # Uses: 20232
"\012\000\000\000\000\000\000\000" # Uses: 20190
"\000\000\000\000\000\000\000 " # Uses: 20056
"\301\000\000\000\000\000\000\000" # Uses: 19940
"\376\000\000\000\000\000\000\000" # Uses: 20123
"\000\000\000\000\000\000\000\010" # Uses: 20145
"\374\377\377\377" # Uses: 20076
"\007\000\000\000" # Uses: 17965
"\010\000\000\000\000\000\000\000" # Uses: 17934
###### End of recommended dictionary. ######
Done 6729037 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.wvoG5h4O2G corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.fsUjAwKHAO corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#8135225	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73956 rss: 42Mb L: 105/3739 MS: 1 EraseBytes-
#8137203	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73974 rss: 42Mb L: 1170/3739 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#8150661	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73429 rss: 42Mb L: 1164/3739 MS: 3 ChangeBit-InsertRepeatedBytes-EraseBytes-
#8153888	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73458 rss: 42Mb L: 1145/3739 MS: 2 ChangeBit-EraseBytes-
#8172300	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73624 rss: 42Mb L: 155/3739 MS: 2 InsertByte-EraseBytes-
#8225715	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73443 rss: 42Mb L: 1142/3739 MS: 5 InsertByte-ChangeBit-CrossOver-EraseBytes-InsertByte-
#8246791	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73632 rss: 42Mb L: 65/3739 MS: 1 EraseBytes-
#8268523	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73826 rss: 42Mb L: 181/3739 MS: 2 CopyPart-EraseBytes-
#8268625	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73827 rss: 42Mb L: 223/3739 MS: 2 ChangeBinInt-EraseBytes-
#8315351	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73587 rss: 42Mb L: 143/3739 MS: 1 EraseBytes-
#8367952	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73403 rss: 42Mb L: 618/3739 MS: 1 EraseBytes-
#8388608	pulse  cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73584 rss: 42Mb
#8423016	REDUCE cov: 428 ft: 734 corp: 141/22Kb lim: 4096 exec/s: 73243 rss: 42Mb L: 1704/3739 MS: 4 ChangeASCIIInt-ChangeBit-ChangeByte-EraseBytes-
#8437053	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73365 rss: 42Mb L: 334/3739 MS: 2 CopyPart-EraseBytes-
#8455941	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73529 rss: 42Mb L: 1024/3739 MS: 3 CopyPart-ChangeBinInt-EraseBytes-
#8479014	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73730 rss: 42Mb L: 781/3739 MS: 3 EraseBytes-ChangeBit-CopyPart-
#8551660	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73721 rss: 42Mb L: 165/3739 MS: 1 EraseBytes-
#8604841	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73545 rss: 42Mb L: 156/3739 MS: 1 EraseBytes-
#8638899	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73211 rss: 42Mb L: 762/3739 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#8668671	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73463 rss: 42Mb L: 578/3739 MS: 2 PersAutoDict-EraseBytes- DE: "\016\006"-
#8753962	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73562 rss: 42Mb L: 612/3739 MS: 1 EraseBytes-
#8775578	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73744 rss: 42Mb L: 175/3739 MS: 1 EraseBytes-
#8835859	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73632 rss: 42Mb L: 172/3739 MS: 1 EraseBytes-
#8848701	REDUCE cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73739 rss: 42Mb L: 18/3739 MS: 2 EraseBytes-CopyPart-
#8850141	DONE   cov: 428 ft: 734 corp: 141/21Kb lim: 4096 exec/s: 73141 rss: 42Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 17929
"\003\000\000\000\000\000\000\000" # Uses: 16811
"\012\000\000\000\000\000\000\000" # Uses: 17161
"\012\000" # Uses: 18109
"\271\377\377\377" # Uses: 17396
"\377\377\377\377\377\377\377\377" # Uses: 16775
"1\0320\030\006\010+\006\001\005\005\007" # Uses: 16073
"\016\006" # Uses: 17893
"\005\000\000\000\000\000\000\000" # Uses: 16862
"\001\000\000\030" # Uses: 17458
"\000\000\000\000\000\000\000\016" # Uses: 16647
"\201\000\000\000" # Uses: 17369
"\000\001\000\000\000\000\000\000\002\000W\374\001\000\376O" # Uses: 15428
"\016\032\000\000\000\000\000\000" # Uses: 16625
"\027\000\000\000" # Uses: 17438
"\377\377\377\377\377\377\377\000" # Uses: 16676
"\377\036" # Uses: 17986
"\001\000\000\000\000\000\000>" # Uses: 16753
"\015H\005\000j\024\0000jjjjjj\000\000\000\000\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"\"" # Uses: 12341
"\362\377\337\000\260\267\200\377\260\260\260\200\001\377\260\200\377\260\242\260\377\004\000\000\000\000\000\000\260\267\200\377\260V\260\200\001\377\260\200\377\260\242\260\260\001" # Uses: 12748
"\000\000\000\000\000\000\000\000" # Uses: 16433
"\031\003\015\201\225\005\000\000\000\000\000\000\000\000\206\022\233\004\367\001\267I|||||||||||||||||||||||||||||||UUUUUUUUUUU" # Uses: 12199
"D\000\000\000\000\000\000\000" # Uses: 16595
"\\\000" # Uses: 17470
"\022\000" # Uses: 17576
"\001\000\000\000\000\000\000\274" # Uses: 16421
"\377\377\377\001" # Uses: 17238
"\001\000\000\000\000\000\000!" # Uses: 16139
"\000\000\000\000\000\000\000\034" # Uses: 16258
"\202\001h\003\000\000\000\000\000\000\000\000\377\377\377\000\000\000\000\000\000\377\377\377\377\377\000\005\012\377\377\377\377\377\005\012\000\377\377\377\377\377\020\000\377\377\377\377\377\020\260\000\377\377\377\377\377\020\377\377\005\012\000\377" # Uses: 11871
"\377\377\377\377\377\377\377N" # Uses: 15709
"\377\377\377\377\377\377\377\000\030\372\200\377\260\260\260\200\001\377\260\372\200\377\377\020\260\267\200\337\260\260\377\000\000\000\036\260\200\020\260\267\200\377\260\2602\377\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000" # Uses: 11403
"\001\000\000\012" # Uses: 15813
"\015\021\377*\377\337\375\367\376\375A\375f\377\337\200\377" # Uses: 13992
"\000\030" # Uses: 15637
"1\0220\020" # Uses: 15334
"\377\377\377\377\377\377\377\020" # Uses: 14436
"\347\000\000\000\000\000\000\000" # Uses: 13529
"\3160\201\313\006\010+\006\001\005\005\007\031\003\015\201\276\201\377\377\377\377\377\377\377\000\030\372\200\377\260\260\260\200\001\377\260\372\200\377\377\020\260\267\200\337\260\260\377\000\000\000\036\260\200\020\260\267\200\377\260\260\377\000" # Uses: 9973
"\377\177" # Uses: 13541
"\177\000" # Uses: 13234
"+\006\001\005\005\007\031\003\015\023\377\377\377\377\000\377\377\377\377" # Uses: 11109
"+\006\001\005\005\007\031\003\015V\204H\207'\022\206'\204\000\302\022\204\022'\004\367\000\000\000\000\000\000\000\010\001\267'\004\367\001\267IH\206'\022\206'\204\000\302\022\204\022'\004\267\001\367I\206H\206\022" # Uses: 8969
"\377\377\377\377\377\377\377\003" # Uses: 11843
"\377\377\377\377\377\377\000%" # Uses: 11329
"\377\377\377\377\377\377\000C" # Uses: 11279
"\003@\000\000\000\000:\000\000\000\000\000\000\000\000\000\000\000\000" # Uses: 9786
"\257\377\377\377" # Uses: 11429
"\000\003" # Uses: 10971
"\015\201\243\377\377\377\377\377\377\000%\267\200\036\260\200\001\377\260\001\000\000\001\377\260\001\260\200\001\377\260\001\000\001\377\260\000\000\000\036\260\200\001\377\262\001\000\020\377\260&\260\001\000\000\000\000\000\000\000\000\000\000\000" # Uses: 7565
"\023\000\000\000\000\000\000\000\016\260\200\002\003\260\260$$d$" # Uses: 5733
"\001\002" # Uses: 5780
###### End of recommended dictionary. ######
Done 8850141 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.fsUjAwKHAO corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.r8MNFh3boT corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\037\000\000\020" # Uses: 35559
"\025\000\000\240" # Uses: 35006
"\036\000\000 " # Uses: 35221
"U\004`" # Uses: 35113
"\201\001\000\000\000\000\000\000" # Uses: 34786
"$\004\006" # Uses: 34875
"\020\000\000 " # Uses: 35154
"?\000\000\177" # Uses: 34830
"]\004\006" # Uses: 34611
"\000\000\000\000\000\000\000\000" # Uses: 34831
"\377\377\377\377\377\377\377\010" # Uses: 34723
"@\000\000\014" # Uses: 34725
"\267\004\006" # Uses: 34660
" \000\000\020" # Uses: 34474
"cenoe" # Uses: 34334
"\300\000\000\014" # Uses: 34777
"U\004\210" # Uses: 34359
"mounta9\227\207 vie" # Uses: 33686
"cEnoe" # Uses: 34052
"o-$" # Uses: 34054
"\221\000\000\000\000\000\000\000" # Uses: 33444
"\010\000\000\000\000\000\000\000" # Uses: 34085
"\236\001\000\000" # Uses: 33492
"\001\000\000\200" # Uses: 33941
"\001\000" # Uses: 33640
"\200\000\000\000\000\000\000\000" # Uses: 33465
"\201\000\000" # Uses: 33440
"\000\000\000\000\000\000\000@" # Uses: 33067
"c\326a?\000\000\177\000\000\000" # Uses: 33080
"oOf" # Uses: 32912
"T\004\006" # Uses: 32295
"\000\000\000\000\000\000\000\004" # Uses: 32070
"-\000\000\000\000\000\000\000" # Uses: 31943
"w\000\000\000\000\000\000\000" # Uses: 31931
"\021\000\000\000\000\000\000\000" # Uses: 31466
"\021\000\000\000" # Uses: 31915
"@\000\000" # Uses: 31846
"\270\000\000\000\000\000\000\000" # Uses: 31556
"e0" # Uses: 31705
"\007\000\000\200" # Uses: 31334
"s1" # Uses: 31049
"\376\377\377\377\377\377\377\377" # Uses: 30944
"\377\177" # Uses: 31493
"\377\377\377\015" # Uses: 31174
"U\005\010" # Uses: 31106
"\340\000\000\022" # Uses: 30976
"ca" # Uses: 30991
"\022\000" # Uses: 30878
"\000\000\000\352" # Uses: 29379
"\035\000\000@" # Uses: 28504
"ca\000\000\000 lif\377" # Uses: 28449
"us" # Uses: 28514
"\017\000\000 " # Uses: 28456
"U\006\023" # Uses: 28239
"cal\200\000ornia" # Uses: 28238
"\023\000\000\000" # Uses: 27648
"\016\000\000 " # Uses: 26396
"\377\377ki" # Uses: 25480
"U\002\010" # Uses: 25155
"U\004]" # Uses: 24765
"\377\377\377\237" # Uses: 24581
"\031\000\000\000" # Uses: 24278
"\337\000\000\004" # Uses: 23562
"?0" # Uses: 23274
"cal\200\375\000\006nia" # Uses: 22248
"\023U\004" # Uses: 20818
"\375\320" # Uses: 20770
"\334\334" # Uses: 20771
"\000\200" # Uses: 20082
"\000\000\000\000\000\000\000\266" # Uses: 18447
"\000\000\000\000\000\000\000\011" # Uses: 18141
"US" # Uses: 17894
"A\000\000\015" # Uses: 17553
"\000\000\000\016" # Uses: 15005
"=\000\000\000\000\000\000\000" # Uses: 14097
"\006\004\023" # Uses: 13358
"u0\"\244 0\006\003u\004\006\355\365" # Uses: 7248
"\011\000\000\000" # Uses: 7159
###### End of recommended dictionary. ######
Done 51097998 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.r8MNFh3boT corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.hDdlIvaq1C corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#28710210	NEW    cov: 723 ft: 1856 corp: 674/102Kb lim: 4580 exec/s: 337767 rss: 42Mb L: 969/969 MS: 4 CrossOver-CrossOver-CrossOver-CrossOver-
#29577567	REDUCE cov: 723 ft: 1856 corp: 674/102Kb lim: 4580 exec/s: 328639 rss: 42Mb L: 468/969 MS: 2 PersAutoDict-EraseBytes- DE: "\275\001\000\000\000\000\000\000"-
#29924667	REDUCE cov: 723 ft: 1856 corp: 674/102Kb lim: 4580 exec/s: 325268 rss: 42Mb L: 835/969 MS: 5 InsertRepeatedBytes-CrossOver-PersAutoDict-ChangeBinInt-EraseBytes- DE: ",\003\000\000\000\000\000\000"-
#29994621	NEW    cov: 723 ft: 1857 corp: 675/102Kb lim: 4580 exec/s: 326028 rss: 42Mb L: 492/969 MS: 4 EraseBytes-InsertRepeatedBytes-CopyPart-CopyPart-
#30987880	NEW    cov: 723 ft: 1859 corp: 676/103Kb lim: 4580 exec/s: 316202 rss: 42Mb L: 969/969 MS: 4 CrossOver-ChangeBinInt-CrossOver-CopyPart-
#31207492	NEW    cov: 723 ft: 1860 corp: 677/104Kb lim: 4580 exec/s: 315227 rss: 42Mb L: 969/969 MS: 2 ChangeBit-CopyPart-
#31762532	NEW    cov: 723 ft: 1861 corp: 678/105Kb lim: 4580 exec/s: 311397 rss: 42Mb L: 969/969 MS: 5 ChangeByte-ShuffleBytes-CrossOver-CrossOver-CopyPart-
#31950300	REDUCE cov: 723 ft: 1861 corp: 678/105Kb lim: 4580 exec/s: 310197 rss: 42Mb L: 342/969 MS: 3 EraseBytes-PersAutoDict-ChangeByte- DE: "\023\000\000\000\000\000\000\000"-
#32059848	REDUCE cov: 723 ft: 1861 corp: 678/105Kb lim: 4580 exec/s: 308267 rss: 42Mb L: 100/969 MS: 3 ChangeByte-CMP-EraseBytes- DE: ";ACM"-
#32227616	REDUCE cov: 723 ft: 1861 corp: 678/105Kb lim: 4580 exec/s: 306929 rss: 42Mb L: 95/969 MS: 3 EraseBytes-CopyPart-CopyPart-
#32354960	NEW    cov: 723 ft: 1862 corp: 679/106Kb lim: 4580 exec/s: 308142 rss: 42Mb L: 969/969 MS: 4 ChangeBinInt-CrossOver-ChangeByte-CrossOver-
#32356436	REDUCE cov: 723 ft: 1862 corp: 679/106Kb lim: 4580 exec/s: 308156 rss: 42Mb L: 66/969 MS: 1 EraseBytes-
#32968771	NEW    cov: 723 ft: 1863 corp: 680/106Kb lim: 4580 exec/s: 302465 rss: 42Mb L: 492/969 MS: 5 ChangeBinInt-CrossOver-ChangeBit-ChangeASCIIInt-CrossOver-
#33170945	REDUCE cov: 723 ft: 1864 corp: 681/107Kb lim: 4580 exec/s: 301554 rss: 42Mb L: 468/969 MS: 4 ShuffleBytes-CopyPart-CrossOver-CrossOver-
#33308641	NEW    cov: 723 ft: 1865 corp: 682/108Kb lim: 4580 exec/s: 302805 rss: 42Mb L: 969/969 MS: 1 CopyPart-
#33554432	pulse  cov: 723 ft: 1865 corp: 682/108Kb lim: 4580 exec/s: 299593 rss: 42Mb
#33591393	NEW    cov: 724 ft: 1866 corp: 683/108Kb lim: 4580 exec/s: 299923 rss: 42Mb L: 492/969 MS: 2 ChangeBinInt-ChangeByte-
#33666234	NEW    cov: 724 ft: 1867 corp: 684/109Kb lim: 4580 exec/s: 300591 rss: 42Mb L: 492/969 MS: 1 CopyPart-
#33733239	REDUCE cov: 724 ft: 1867 corp: 684/109Kb lim: 4580 exec/s: 298524 rss: 42Mb L: 479/969 MS: 5 PersAutoDict-CMP-ChangeByte-EraseBytes-PersAutoDict- DE: "\001\000\000\000\000\000\000\000"-"\000\000\000\000\000\000\000\004"-"\310\001\000\000\000\000\000\000"-
#33753832	NEW    cov: 724 ft: 1868 corp: 685/110Kb lim: 4580 exec/s: 298706 rss: 42Mb L: 969/969 MS: 3 CopyPart-ChangeASCIIInt-CopyPart-
#33780678	NEW    cov: 724 ft: 1869 corp: 686/110Kb lim: 4580 exec/s: 298944 rss: 42Mb L: 492/969 MS: 1 CopyPart-
#34197917	NEW    cov: 724 ft: 1870 corp: 687/111Kb lim: 4580 exec/s: 297373 rss: 42Mb L: 969/969 MS: 4 ChangeASCIIInt-CopyPart-CrossOver-CrossOver-
#34206532	NEW    cov: 724 ft: 1871 corp: 688/112Kb lim: 4580 exec/s: 297448 rss: 42Mb L: 969/969 MS: 5 ChangeBit-CrossOver-ChangeBinInt-CopyPart-CrossOver-
#34734778	REDUCE cov: 724 ft: 1871 corp: 688/112Kb lim: 4580 exec/s: 294362 rss: 42Mb L: 190/969 MS: 1 EraseBytes-
#35060456	NEW    cov: 724 ft: 1873 corp: 689/112Kb lim: 4580 exec/s: 292170 rss: 42Mb L: 242/969 MS: 3 ChangeByte-CopyPart-CopyPart-
#35139453	REDUCE cov: 724 ft: 1874 corp: 690/113Kb lim: 4580 exec/s: 292828 rss: 42Mb L: 468/969 MS: 2 CrossOver-CrossOver-
#35151123	DONE   cov: 724 ft: 1874 corp: 690/113Kb lim: 4580 exec/s: 290505 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 86880
"\202\201\201\201\201\201\201\201" # Uses: 85804
"9\000\000\000" # Uses: 86146
"\203\201\201\201" # Uses: 86405
"\020\265Nv" # Uses: 86651
"\000\000\000\000\000\000\000\004" # Uses: 85511
"PNCA" # Uses: 85902
"&&&&" # Uses: 86060
"ONCA" # Uses: 85742
"\001\000\000\000\000\000\000\002" # Uses: 83849
"QNC\013" # Uses: 83819
"\010\000\000\000\000\000\000\000" # Uses: 83529
"\000\000\000\000\000\000\000\000" # Uses: 83359
"\005\000\010\000" # Uses: 82729
"\000\000\000\000\000\000\000(" # Uses: 82242
"'CNP" # Uses: 82500
"\023\000\000\000\000\000\000\000" # Uses: 81313
"3\000\000\000\000\000\000\000" # Uses: 81572
"\"\000\000\000\000\000\000\000" # Uses: 81633
"\034\011\377\377" # Uses: 79842
"ONC-" # Uses: 79016
"\205\000\000\000\000\000\000\000" # Uses: 78075
"\001\000\000\000\000\000\000\000" # Uses: 78504
"9\000\000o" # Uses: 78409
"CA\011:" # Uses: 78259
"QNCA" # Uses: 77909
"\233\231\243\232" # Uses: 77211
"\030\000\000\000\000\000\000\000" # Uses: 75061
"\000\000\000\000\000\000\000\010" # Uses: 71857
"\377\377\377\001" # Uses: 70433
"\201\000\000\000\000\000\000\000" # Uses: 64688
"\237\000\000\000\000\000\000\000" # Uses: 59079
"\000\000\000\000" # Uses: 57055
"QNCE" # Uses: 52933
"\004\000\000\000\000\000\000\000" # Uses: 48030
"/\000\000\000\000\000\000\000" # Uses: 47998
"\362\326\215X" # Uses: 47515
"|\000\000\000\000\000\000\000" # Uses: 46286
"L\000\000\000\000\000\000\000" # Uses: 46448
"\333\000\000\000\000\000\000\000" # Uses: 45793
"N\000\000\000\000\000\000\000" # Uses: 44893
"\024\000\000\000\000\000\000\000" # Uses: 39921
"\325\001\000\000\000\000\000\000" # Uses: 33078
"\262\003\000\000\000\000\000\000" # Uses: 30447
"\035\000\000\000\000\000\000\000" # Uses: 22508
",\003\000\000\000\000\000\000" # Uses: 14890
"\220\003\000\000\000\000\000\000" # Uses: 14065
"\275\001\000\000\000\000\000\000" # Uses: 13301
"\310\001\000\000\000\000\000\000" # Uses: 12591
";ACM" # Uses: 5618
###### End of recommended dictionary. ######
Done 35151123 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.hDdlIvaq1C corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.7L2W2lkrsd corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 122
```
"X\000\000\000\000\000\000\000" # Uses: 4512
"\035\000\000\000\000\000\000\000" # Uses: 4296
"\001\000\000\000\000\000\000\007" # Uses: 4526
"\015\000\000\000\000\000\000\000" # Uses: 4427
"\001\000\000\000\000\000\000\014" # Uses: 4461
"\000\000\000\000\000\000\000\007" # Uses: 4334
"\000\000\000\000\000\000\000\020" # Uses: 4355
"\001\000\000\000\000\000\001." # Uses: 4366
"\"\000\000\000\000\000\000\000" # Uses: 4296
"\376\377\377\377\377\377\377\003" # Uses: 4192
"\000\000\000\000\000\000\000%" # Uses: 4041
"\001\000\000\000\000\000\000\006" # Uses: 4103
"\000\000\000\000\000\000\000\003" # Uses: 4091
"\377\377\377\377\377\377\377\234" # Uses: 4074
")\252\252\252\252\252\252\253" # Uses: 4038
"\036\002\000\000\000\000\000\000" # Uses: 3939
"\001\000\000\000\000\000\000l" # Uses: 3840
"\000\000\000\000\000\000\000\034" # Uses: 3846
"\377\377\377\377\377\377\377\217" # Uses: 3912
"\347\000\000\000\000\000\000\000" # Uses: 3871
"\001\000\000\000\000\000\000[" # Uses: 3782
"TUUUUUUU" # Uses: 3806
"x\000\000\000\000\000\000\000" # Uses: 3758
"\377\000\000\000\000\000\000\000" # Uses: 3789
"\377\377\377\002" # Uses: 3646
"\014\000\000\000\000\000\000\000" # Uses: 3570
"\000\000\000\000\000\000\000\025" # Uses: 3607
"\000\000\000\000\000\000\000\231" # Uses: 3542
"\000\000\000\000\000\000\000@" # Uses: 3548
"\377\377\377\377\377\377\377C" # Uses: 3457
"\000\000\000\000\000\000\000\001" # Uses: 3359
"\001\000\000\000\000\000\001\273" # Uses: 3347
"\037\000\000\000\000\000\000\000" # Uses: 3400
"\002\377\377\377\377\377\377\377" # Uses: 3281
"\377\377\377\377\377\377\3771" # Uses: 3143
"s\000\000\000\000\000\000\000" # Uses: 3133
"\377\377\377\377\377\377\377\002" # Uses: 2911
"\377\377\377\377\377\377\377\030" # Uses: 2841
"\200\377\377\377\377\377\377\377" # Uses: 2905
"\377\377\377\377\377\377\377\023" # Uses: 2791
"\377\377\377\377\377\377\377\025" # Uses: 2641
"\000\000\000\000\000\000\000\015" # Uses: 2709
"\000\000\000\000\000\000\000$" # Uses: 2692
"\377\377\377\377\377\377\377?" # Uses: 2554
"VUUUUUUU" # Uses: 2501
"\000\000\000\000\000\000\001\000" # Uses: 2480
"\022\000\000\000\000\000\000\000" # Uses: 2402
",\000\000\000\000\000\000\000" # Uses: 2393
"\001\000\000\000\000\000\000\020" # Uses: 2358
"\000\000\000\000\000\000\000\022" # Uses: 2262
"m\000\000\000\000\000\000\000" # Uses: 2167
"\377\377\377\377\377\377\377\022" # Uses: 2075
"\000\000\000\000\000\000\000\032" # Uses: 2061
"\332\001\000\000\000\000\000\000" # Uses: 2007
"\000\000\000\000\000\000\0008" # Uses: 1878
"\377\377\377\377\377\377\377\263" # Uses: 1875
"\177\377\377\377\377\377\377\370" # Uses: 1766
"\001\000\000\000\000\000\000\234" # Uses: 1669
"\000\000\000\000\000\000\000\030" # Uses: 1600
"\001\000\000\000\000\000\000 " # Uses: 1509
"\000\002\000\000\000\000\000\000" # Uses: 1370
"\000\000\000\000\000\000\000\024" # Uses: 1332
"\377\377\377\377\377\377\377Q" # Uses: 1405
"\000\000\000\000\000\000\000\374" # Uses: 1041
"\001\000\000\000\000\000\000=" # Uses: 1063
"\000\004\000\000\000\000\000\000" # Uses: 1044
"\360\000\000\000\000\000\000\000" # Uses: 979
"\000\000\000\000\000\006\034\320" # Uses: 773
"\001\000\000\003" # Uses: 784
"t\000\000\000\000\000\000\000" # Uses: 567
"\260\000\000\000\000\000\000\000" # Uses: 307
"\000\000\000\000\000\000\000Q" # Uses: 231
"\377\377\377\377\377\377\377\004" # Uses: 215
"\377\377\377\377\377\377\377\211" # Uses: 123
"\000\000\000\000\000\000\000Z" # Uses: 134
"\377\377\377\377\377\377\377h" # Uses: 124
"\377\377\377\377\377\377\037\000" # Uses: 88
"\000\000\000\000\000\000\000\036" # Uses: 82
###### End of recommended dictionary. ######
Done 10371571 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.7L2W2lkrsd corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.6YxMevdDkr corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\246\266\001\000\000\000\000\000" # Uses: 3660
"4\\\262\213\035\214\335l\277\370\364\350z!\215\314e\365\363\221" # Uses: 3594
"]\001\000\000\000\000\000\000" # Uses: 3529
"\005\000" # Uses: 3533
"\356\001\000\000" # Uses: 3665
"\001\000\000\000\000\000\001\024" # Uses: 3572
"\023\206\315\242\323\034\324$\334\232F\263\032D<=\177\021q\007" # Uses: 3580
"\036\000\000\340" # Uses: 3530
"\020\001\000\000" # Uses: 3537
"U\035$" # Uses: 3362
"\277\000\000\013" # Uses: 3384
"\241\000\000\001" # Uses: 3454
"\003\000\000\000" # Uses: 3647
"\001UUUUUUU" # Uses: 3435
"\010\000\000\000\000\000\000\000" # Uses: 3274
"\200\000" # Uses: 3405
"\035\007\000\000\000\000\000\000" # Uses: 3257
"\000\000\000\000\000\000\001\022" # Uses: 3306
"\246\006\000\000\000\000\000\000" # Uses: 3310
"\023\001\000\000\000\000\000\000" # Uses: 3224
"\377\377\377\377\377\377\377\010" # Uses: 3247
"\000\000\000\000\000\000\000\002" # Uses: 3258
"\000\000\000\000\000\000\000\001" # Uses: 3265
"=\000\000\000\000\000\000\000" # Uses: 3123
"\001\000\000\001" # Uses: 3132
"\030\000\000\000" # Uses: 2918
"\003\000" # Uses: 3105
"\377\377\377\377\377\000SM" # Uses: 2919
"\001\000\000\000\000\000\007\036" # Uses: 2954
"\000\275" # Uses: 2929
"\377\377\374\320" # Uses: 2938
"\000\000\001\001" # Uses: 2782
"\314\002\000\000" # Uses: 2854
"test intemriedate ca" # Uses: 2787
"y\362\221G\004:\367\366\017\230\\:\250=\202d\335\315\230\252" # Uses: 2727
"\001\000\000\003" # Uses: 2796
"\333\253(U\366]\302\363\375\231@\341\035s\2419\361\207\220\334" # Uses: 2758
"\325\377\377\377" # Uses: 2756
"\012\000" # Uses: 2803
"\377\377\377\377\377\377\000\241" # Uses: 2812
"\372\001\000\000\000\000\000\000" # Uses: 2730
"\020\000\000 " # Uses: 2760
"\001\000\000\000\000\000\000\004" # Uses: 2633
"\377\377\377\377\377\377\377\007" # Uses: 2666
"\310\322yq\020\000\372\347\373\034\376\341\240\261\025\032D\221\022'" # Uses: 2560
"\201\000" # Uses: 2524
"\300\001\000\000\000\000\000\000" # Uses: 2387
"_\000\000\013" # Uses: 2414
"\377\377\377\377\377\0016\301" # Uses: 2374
"\253\002\000\000\000\000\000\000" # Uses: 2232
"\"\001\000\000" # Uses: 2361
"\353\377\377\377" # Uses: 2314
"\001\030" # Uses: 2285
"\201\000\000\000" # Uses: 2229
"\000\000\000\000\000\000\001\226" # Uses: 2009
"\314\001" # Uses: 1891
"0\015=\011*\206H\206\367\015\001\001\013\005\000" # Uses: 1936
"\377\377\377\026" # Uses: 1818
"\000\000\000\000\000\000\000>" # Uses: 1716
"\376\377\377\374" # Uses: 1589
"\001\200" # Uses: 1573
"\377\377\377\377\377\377\377\270" # Uses: 1532
"\001\000\001\224" # Uses: 1483
"\001\020" # Uses: 1490
"\004\000\000\000" # Uses: 1304
"\272\220\377l\364\270`\262\277,\370\266\2670\016\303\032\300\226\304" # Uses: 1371
"\377\377\377\353" # Uses: 1236
"\000\271" # Uses: 893
"\377\377\377\034" # Uses: 900
"l\312\340\211\353\261np\017\030\372\240g\306\020\\a\341\273\245" # Uses: 742
"\377\377\001\275" # Uses: 627
"\001\000\000\000\000\000\000\010" # Uses: 660
"\261\373\374" # Uses: 613
"\022\001\000\000\000\000\000\000" # Uses: 339
"\001\205" # Uses: 365
"\003\252\252\252\252\252\252\252" # Uses: 315
"\375\377\377\377\377\377\377\377" # Uses: 116
"\000\000\000\000\000\000\010c" # Uses: 79
###### End of recommended dictionary. ######
Done 11037868 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.6YxMevdDkr corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.A0lApjr4bB corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\201\000\000\004" # Uses: 19119
"\001\000\000\000\000\000\0006" # Uses: 18571
"U=%" # Uses: 18729
"\000\000\000\014" # Uses: 19313
"U\035#" # Uses: 19020
"+\006\000" # Uses: 19032
"\277\010" # Uses: 18860
"\240\000\000\000" # Uses: 18896
"\177\001\000\000\000\000\000\000" # Uses: 18420
"\001\000\000\002" # Uses: 18872
"\001\017" # Uses: 19199
"\000\000\001\266" # Uses: 18817
"\001\000\000\000\000\000\000\025" # Uses: 18531
"+\006\001\004\001\2027\024" # Uses: 18500
"\001\000\000\000\000\000\000*" # Uses: 18775
"\000\000\000\000\000\000?\274" # Uses: 18370
"\000\000\000\001" # Uses: 18884
"`\000\000[" # Uses: 18872
"*\206H\206\367\015\001\011" # Uses: 18663
"\002\000" # Uses: 18949
"\002\000\000\000" # Uses: 18664
"\001\000\000\000'\257\315k" # Uses: 18441
"\001\000\000\240" # Uses: 18737
"+\006\001" # Uses: 18765
"\012\000\000\000\000\000\000\000" # Uses: 18287
"\007\000" # Uses: 18659
"\020\000\000 " # Uses: 18796
"\026\000" # Uses: 18694
"*\206H\206\367\014\001\011\017" # Uses: 18449
"\006\000\000\000" # Uses: 18588
"9\000\000\000\000\000\000\000" # Uses: 18336
"A\000\000\017" # Uses: 18447
"l\006\000\000\000\000\000\000" # Uses: 18270
"\177\000\000\000\000\000\000\000" # Uses: 17834
"\216\006" # Uses: 18093
"\201\000\000\000" # Uses: 17647
"\177\000" # Uses: 17731
" \000\000\020" # Uses: 17578
"\377\377\377\001" # Uses: 17537
"\377\377\377\377\377\377\003\330" # Uses: 17510
"\370\377\377\377\377\377\377\177" # Uses: 17107
"\376\377\377\377" # Uses: 17488
"\015\000" # Uses: 17759
"\001\000\001\272" # Uses: 17193
"\000\000\000\000\000\000\000\002" # Uses: 16969
"\000\000\000\000\000\000\000." # Uses: 16882
"\377\377\377\377\377\377\377\006" # Uses: 16827
"!\000\000\025" # Uses: 17054
"U\035\030" # Uses: 16918
"@\000\000\015" # Uses: 16753
"\177\377\377\377\377\377\377\370" # Uses: 16258
"\377\377\377\377\377\377\000l" # Uses: 16379
"\001\000\000\000\000\000\000-" # Uses: 15841
"\001\000\000\000\000\000\000\004" # Uses: 16056
"\\\004\000\000\000\000\000\000" # Uses: 15871
"TUUUUUU\001" # Uses: 15295
",\000\000\000\000\000\000\000" # Uses: 15019
"\001\211" # Uses: 15183
"\002\000\000\000\000\000\000\000" # Uses: 14579
"\017\000" # Uses: 14314
"\035\000\000\000\000\000\000\000\017" # Uses: 12569
"\030\000\000\000" # Uses: 13187
"+\006\025\002\004\202\001\001" # Uses: 12070
"+\006\001\005\005\007\001\001" # Uses: 11102
"U'#" # Uses: 10871
"\240\000\000\001" # Uses: 9567
"U\035\012" # Uses: 9138
"*\000\000\000" # Uses: 9015
"\000\000\000\327" # Uses: 8883
"\000\000\000\000\000\000\003\031" # Uses: 8819
"l\002" # Uses: 8220
"\000\000\000\000\000\000\001\363" # Uses: 8201
"U\035\036" # Uses: 7138
"U\035\027" # Uses: 6984
"#\006\001\000\000\000\025\000\001" # Uses: 6586
"+\005\375" # Uses: 5694
"\377\377\377\377\377\377\3778" # Uses: 4093
"\001\000" # Uses: 1636
###### End of recommended dictionary. ######
Done 26016288 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.A0lApjr4bB corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.96gSAKt05X corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 122
```
".\000\000\000" # Uses: 21734
"\000\000\000\000\000\000\000\000" # Uses: 21687
"\377\377\377\377\377\377\377\001" # Uses: 21337
"\377\377\377\377\377\377\377\216" # Uses: 21885
"\024\000\000@" # Uses: 21732
"\000\000\377\376" # Uses: 21567
"\377\013" # Uses: 21802
"\320\000\000\000\000\000\000\000" # Uses: 21568
"\000\000\000\200" # Uses: 21582
"\001\000\000\000\000\000\000\240" # Uses: 21655
"\376\377" # Uses: 21722
"?\000\000\031" # Uses: 21969
"\377\377\377\377\377\377\377\377" # Uses: 21557
"\377\377" # Uses: 21590
"\200\000" # Uses: 21736
"\001\200" # Uses: 21404
"\377\342}\032\000\000\000\000" # Uses: 21489
"p\000\000\000" # Uses: 21453
"\000\000\000`" # Uses: 21744
"\0043333333" # Uses: 21747
"\000\200" # Uses: 21680
"\006\000\000\000\000\000\000\000" # Uses: 21581
"\001\000\000\036" # Uses: 21318
"4333333\003" # Uses: 21229
"\000\000\000\000\000\000\000\015" # Uses: 21643
"\375\320" # Uses: 21600
"\376\377\377\377" # Uses: 21623
" \000\000\000\000\000\000\000" # Uses: 21268
"\001\000\000\000\000\000\000\000" # Uses: 21404
"\001\000\000\000\000\000\000'" # Uses: 21289
"\001\000\000\000\000\000\000\004" # Uses: 21229
"\001\034" # Uses: 21513
"\001\000\000\000\000\000\000\003" # Uses: 21019
"\377\377\376\376" # Uses: 21212
"\376\377\377\377\377\377\377\377" # Uses: 21223
"\377\377\374\320" # Uses: 20969
"\000\000\000\000\000\000\001\011" # Uses: 21075
"\201\000" # Uses: 21334
"\024\000\000\000\000\000\000\000" # Uses: 21163
"x\001\000\000" # Uses: 21204
"\005\000\000\000\000\000\000\000" # Uses: 20924
"\000X" # Uses: 21252
"\001\000\000\000\000\000\0011" # Uses: 20728
"x\001" # Uses: 20907
"\000\000\000o" # Uses: 20895
"\004\000\000`" # Uses: 20655
"\004\000\000\000\000\000\000\000" # Uses: 20850
"\000\000\000c" # Uses: 20803
"U\000\000\000" # Uses: 20731
"\377\377\377\020" # Uses: 20755
"F\001\000\000\000\000\000\000" # Uses: 20364
"\001\010" # Uses: 20405
"\377\377\000\000" # Uses: 20582
"\377\177" # Uses: 20434
"\007\000" # Uses: 20481
"\021\000\000\300" # Uses: 20247
"\000\000\000\000\000\000\000\034" # Uses: 20071
"\322\002\000\000\000\000\000\000" # Uses: 19632
"\020\000\000\000\000\000\000\000" # Uses: 19157
"\001\000\000\000" # Uses: 19199
"\376\320" # Uses: 18992
"\001\000\375\360" # Uses: 18933
"\000\000\000\000\000\000\000\011" # Uses: 18133
"\244\000\000\000\000\000\000\000" # Uses: 18096
"\377\377\377\377\377\377\377\000" # Uses: 17842
"\000\000\000\000\000\000\000\213" # Uses: 17965
"\377\377\377\377\377\377\377\307" # Uses: 15626
"\001\000\000v" # Uses: 15643
"\000\000\000\000\000\000\001)" # Uses: 15022
"\020\000\000 " # Uses: 15076
"\377\377\377\177" # Uses: 14575
"\351\000\000\000\000\000\000\000" # Uses: 14438
"\377\377\377\377\377\377\353\260" # Uses: 13153
"\000\000\000H" # Uses: 10952
"\377N" # Uses: 10813
"\000\000\000\000" # Uses: 9315
"\007\000\000\000" # Uses: 3545
"\022\000" # Uses: 3515
###### End of recommended dictionary. ######
Done 17823292 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.96gSAKt05X corpus/parse_name`
```

