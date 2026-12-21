# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: fc1f8f6e70f19c2e632a89cf9097fe6570d30f95
run: https://github.com/NDevTK/APIClient/actions/runs/50906633595 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 16
```
  Downloaded toml_datetime v1.1.1+spec-1.1.0
  Downloaded serde_derive v1.0.228
  Downloaded once_cell v1.21.4
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded unicode-ident v1.0.24
  Downloaded clap v4.6.1
  Downloaded serde_core v1.0.228
  Downloaded tempfile v3.27.0
  Downloaded getrandom v0.4.2
  Downloaded crossbeam-epoch v0.9.18
  Downloaded proc-macro2 v1.0.106
  Downloaded rayon-core v1.13.0
  Downloaded indexmap v2.14.0
  Downloaded rayon v1.12.0
  Downloaded serde_json v1.0.150
  Downloaded clap_builder v4.6.0
  Downloaded hashbrown v0.17.1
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
   Compiling zmij v1.0.21
   Compiling utf8parse v0.2.2
   Compiling syn v2.0.117
   Compiling crossbeam-epoch v0.9.18
   Compiling anstyle-parse v1.0.0
   Compiling serde v1.0.228
   Compiling anstyle v1.0.14
   Compiling rayon-core v1.13.0
   Compiling colorchoice v1.0.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling thiserror v2.0.18
   Compiling getrandom v0.4.2
   Compiling serde_json v1.0.150
   Compiling camino v1.2.2
   Compiling anstyle-query v1.1.5
   Compiling rustix v1.1.4
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling winnow v1.0.3
   Compiling clap_lex v1.1.0
   Compiling cfg-if v1.0.4
   Compiling anyhow v1.0.102
   Compiling linux-raw-sys v0.12.1
   Compiling itoa v1.0.18
   Compiling memchr v2.8.0
   Compiling heck v0.5.0
   Compiling bitflags v2.11.1
   Compiling strsim v0.11.1
   Compiling current_platform v0.2.0
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling clap_builder v4.6.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling fastrand v2.4.1
   Compiling once_cell v1.21.4
   Compiling rayon v1.12.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling tempfile v3.27.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 14.91s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.lNp9e0vAw6 corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 194
```
"\001\000\000\000\000\000\000\004" # Uses: 336
"\000\010" # Uses: 299
"\370\000\000\000" # Uses: 320
"\001\000\000\363" # Uses: 331
"\000\000\000\000\000\000\377\377" # Uses: 287
"\206\000\000\000" # Uses: 316
"\002\305" # Uses: 269
"\033\005" # Uses: 301
"\001\000\000\000\000\000\005r" # Uses: 275
"\020\000\000\000" # Uses: 287
"\346\002\000\000\000\000\000\000" # Uses: 281
"\011\000\000\000" # Uses: 287
"\023\000\000\000\000\000\000\000" # Uses: 263
"\000\000\000\000\000\000\022\036" # Uses: 256
"\004\000\000\000\000\000\000\000" # Uses: 293
"\001\000\000\010" # Uses: 257
"D\000\000\000" # Uses: 274
"\001\013" # Uses: 260
"\376\377\377\377\377\377\377\377" # Uses: 279
"\001\000\002H" # Uses: 273
"\000\000\000\000\000\000\000\025" # Uses: 273
"\377\377\377\377\377\377\377;" # Uses: 292
"\013\014\000\000\000\000\000\000" # Uses: 265
"\376\377\377\377\377\377\377\017" # Uses: 275
"\001\005" # Uses: 259
"\000\000\000\022" # Uses: 223
"\001\000\000\000\000\000\014\014" # Uses: 267
"\000\000\005\372" # Uses: 244
"\377\377\377\003" # Uses: 229
"\001\011" # Uses: 195
"\000\000\000\000\000\000\000\030" # Uses: 234
"\001\000\000\372" # Uses: 224
"\001\000\000\000\000\000\000\030" # Uses: 219
"\000\000\000\200\000\000\000\000" # Uses: 207
"\000\000\000\017" # Uses: 221
"\000\000\000\001" # Uses: 206
"0D" # Uses: 228
"\001\000\000\000\000\000\000@" # Uses: 200
"\022\000\000\000\000\000\000\000" # Uses: 222
"\000\000\000\002" # Uses: 214
"\001\000\0032" # Uses: 199
"\007\000\000\000" # Uses: 178
"\001\320" # Uses: 171
"\001\000\000\000\000\000\000&" # Uses: 200
"\000\000\000\000\000\000\000\001" # Uses: 171
"\021\000\000\000\000\000\000\000" # Uses: 198
"\000\000\000\000\000\000\000\337" # Uses: 183
"\001\000\000\000\000\001\022\260" # Uses: 140
"\001\000\000\007" # Uses: 143
"\000\000\000\004" # Uses: 146
"U\221\000\000\000\000\000\000" # Uses: 150
".\000" # Uses: 147
"\227\000\000\000\000\000\000\000" # Uses: 144
"G\015\000\000\000\000\000\000" # Uses: 137
"M\000\000\000\000\000\000\000" # Uses: 144
"\010\000\000\000\000\000\000\000" # Uses: 108
"\377\027" # Uses: 95
"\000\000\000\000\000\000\000\033" # Uses: 90
"\036\377\377\377\377\377\377\377" # Uses: 84
"\000\000\000\006" # Uses: 96
"\001\010\000\000" # Uses: 89
"\377\377\377\377\377\376\377\377" # Uses: 73
"\022\000" # Uses: 53
"\000\000\000\000\000\000\000\003" # Uses: 55
"\001\030" # Uses: 46
"\233\006\000\000\000\000\000\000" # Uses: 40
"\377\003\000\000" # Uses: 40
"\377\377\377\377\377\004\371\212" # Uses: 40
"\001\000\000\022" # Uses: 45
"\377\377\377\377\377\377\000\023" # Uses: 33
"\241\000" # Uses: 38
"\377\377\377\211" # Uses: 21
"\377\377\377\016" # Uses: 22
"\002\000\000\000\000\000\000\000" # Uses: 20
"\001\000\000\017" # Uses: 3
"\000\005" # Uses: 9
"\032\000\000\000\000\000\000\000" # Uses: 3
"\000\004" # Uses: 2
###### End of recommended dictionary. ######
Done 742481 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.lNp9e0vAw6 corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.z4gD2sM9DN corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"U\007\000\000\000\000\000\000" # Uses: 2640
"\001\000" # Uses: 2530
"\376\377\377\372" # Uses: 2535
"\377\377\377\024" # Uses: 2511
"\027\000\000\000" # Uses: 2604
"\377\020" # Uses: 2500
"\377\377\377\377\377\377\377\002" # Uses: 2470
"\001\000\000\000\000\000\000\035" # Uses: 2447
"0\202\003\2400\202\002\210\240\003\002\001\002\002\024]\211@\316+Su\210\377\216\204p^\211\305\213\321\\\"\3020\015\006\011*\206H\206\367\015\001\001\013\005\0000\0271\0250\023\006\003U\004\003\014\014I" # Uses: 2539
"\000\000\000\014" # Uses: 2501
"\375\377\377\377" # Uses: 2373
"\000\000\000\000\000\000\003\240" # Uses: 2389
"\376\377\377\377\377\377\377\377" # Uses: 2396
"\345\007\000\000\000\000\000\000" # Uses: 2358
"\023\000\000\000" # Uses: 2386
"\377\377\377\014" # Uses: 2326
"\001\000\000\021" # Uses: 2335
"\000\000\000\000\000\000\002\317" # Uses: 2361
"\377\377\377\377\377\377\377\177" # Uses: 2242
"\377\377\377\377\377\377\002\236" # Uses: 2267
" \000\000\020" # Uses: 2256
"\377\377\377\377\377\377\377\000" # Uses: 2100
"\267\003\000\000\000\000\000\000" # Uses: 2136
"\005\000\000\000\000\000\000\000" # Uses: 2093
"\000\000\000\000\000\000\000\007" # Uses: 2086
"+\006\001\005\377\377\377\350" # Uses: 2047
"\370\377\377\377\377\377\377\177" # Uses: 2024
"\000\005" # Uses: 2016
"\003\252\252\252\252\252\252\252" # Uses: 2059
"\236\003\000\000\000\000\000\000" # Uses: 1916
"\000\000\000\000\000\000\000\020" # Uses: 2020
"\200\000\000\002" # Uses: 1966
"\017U\035" # Uses: 1855
"\377\377\377\377\377\377\377\003" # Uses: 1780
"\017U\031" # Uses: 1890
"\377\377\377\377\377\377\001\213" # Uses: 1823
"Q\035#" # Uses: 1857
"\011\000\000\000" # Uses: 1936
"\300\000\000\033" # Uses: 1839
"\200\000\000\003" # Uses: 1752
"\000\000\000\000\000\000\001\024" # Uses: 1742
"\005\000\000\000" # Uses: 1713
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 U\003\244\247\257\363\323;\365y\331p\360A\263\231\263\210\350/\030\037p}H\004k;\033\375\3023" # Uses: 1669
"\010\377\377\377\377\377\377\377" # Uses: 1603
"\015\000\000\000" # Uses: 1565
"\006\000\000\200" # Uses: 1518
"0\015\372\366\325y\267y\010\362\001\001\013\005\000" # Uses: 1512
"\005\001\000\000\000\000\000\000" # Uses: 1476
"\016\000" # Uses: 1453
"2\000\000\000\000\000\000\000" # Uses: 1466
"\257\233:p\206E\010\255\002\315\374\375FH\202}Fc1\333" # Uses: 1476
"\010\000" # Uses: 1454
"0\015\006\011*\206H\206\367\215\001\001\013\005\000" # Uses: 1349
"\006\377\377\377\377\377\377\377" # Uses: 1299
"\001\000\000\200" # Uses: 1299
"\374\377\377\377" # Uses: 1207
"U\035(" # Uses: 1135
"~\377\377\377\377\377\377\371" # Uses: 1192
"\010\000\000\000" # Uses: 1069
"U\035\032" # Uses: 1130
"W\035\017" # Uses: 1181
"\003\000\000\200" # Uses: 1051
"\000\000\000\000\000\000\000\003" # Uses: 984
"t\007W:" # Uses: 1000
"1\0250\023\006\003U\004\003\014\014inte" # Uses: 1015
"\000\000\003x" # Uses: 854
"\021\000\000 " # Uses: 860
"\177\000\000\002" # Uses: 865
"\377\377\377\377\377\377\002\270" # Uses: 754
"\036\000" # Uses: 846
"\201\000\000\000" # Uses: 633
"0\015\367\006\011H*\206\206\015\001\001\013\005\000" # Uses: 549
"\377\377\377\377\377\377\377\001" # Uses: 323
"\001\000\000\000\000\000\000|" # Uses: 303
"!\000\000\013" # Uses: 305
"\373\377\377\377" # Uses: 245
"\000\351" # Uses: 202
"\014\003\005\000\000\000\000\000" # Uses: 47
###### End of recommended dictionary. ######
Done 5755255 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.z4gD2sM9DN corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.gIRtNZexeK corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#47878912	REDUCE cov: 449 ft: 897 corp: 238/10633b lim: 4096 exec/s: 797981 rss: 42Mb L: 7/133 MS: 5 PersAutoDict-ChangeByte-InsertByte-ChangeBinInt-EraseBytes- DE: "\003\000\000@"-
#48396903	REDUCE cov: 449 ft: 897 corp: 238/10632b lim: 4096 exec/s: 793391 rss: 42Mb L: 6/133 MS: 1 EraseBytes-
#53650120	REDUCE cov: 449 ft: 897 corp: 238/10624b lim: 4096 exec/s: 788972 rss: 42Mb L: 13/133 MS: 2 EraseBytes-CrossOver-
#57402263	REDUCE cov: 449 ft: 897 corp: 238/10623b lim: 4096 exec/s: 786332 rss: 42Mb L: 6/133 MS: 3 ChangeASCIIInt-EraseBytes-ChangeByte-
#58371104	NEW    cov: 449 ft: 898 corp: 239/10718b lim: 4096 exec/s: 778281 rss: 42Mb L: 95/133 MS: 1 CrossOver-
#58399690	NEW    cov: 449 ft: 934 corp: 240/10813b lim: 4096 exec/s: 778662 rss: 42Mb L: 95/133 MS: 1 ChangeBit-
#58444816	NEW    cov: 449 ft: 935 corp: 241/10908b lim: 4096 exec/s: 779264 rss: 42Mb L: 95/133 MS: 1 ChangeByte-
#58597863	NEW    cov: 449 ft: 936 corp: 242/11003b lim: 4096 exec/s: 781304 rss: 42Mb L: 95/133 MS: 2 CopyPart-ChangeBit-
#61571611	NEW    cov: 449 ft: 937 corp: 243/11101b lim: 4096 exec/s: 779387 rss: 42Mb L: 98/133 MS: 3 PersAutoDict-ChangeASCIIInt-CMP- DE: "\001\000\000\000\000\000\000\000"-"\001\000\000\000\000\000\000\000"-
#62676233	REDUCE cov: 449 ft: 937 corp: 243/11100b lim: 4096 exec/s: 773780 rss: 42Mb L: 10/133 MS: 2 ChangeBinInt-EraseBytes-
#63205691	REDUCE cov: 449 ft: 937 corp: 243/11093b lim: 4096 exec/s: 780317 rss: 42Mb L: 13/133 MS: 3 PersAutoDict-PersAutoDict-EraseBytes- DE: "0\010"-"\000\000\000\006"-
#64526592	REDUCE cov: 449 ft: 937 corp: 243/11092b lim: 4096 exec/s: 777428 rss: 42Mb L: 12/133 MS: 1 EraseBytes-
#64627775	REDUCE cov: 449 ft: 937 corp: 243/11091b lim: 4096 exec/s: 778647 rss: 42Mb L: 11/133 MS: 3 InsertByte-EraseBytes-CopyPart-
#66925071	REDUCE cov: 449 ft: 937 corp: 243/11088b lim: 4096 exec/s: 778198 rss: 42Mb L: 95/133 MS: 1 EraseBytes-
#66964016	REDUCE cov: 449 ft: 937 corp: 243/11035b lim: 4096 exec/s: 778651 rss: 42Mb L: 42/133 MS: 5 ChangeBinInt-CMP-EraseBytes-CMP-EraseBytes- DE: "\037\000\000\340"-"\001\000\000\000\000\000\000\000"-
#67108864	pulse  cov: 449 ft: 937 corp: 243/11035b lim: 4096 exec/s: 771366 rss: 42Mb
#71581498	REDUCE cov: 449 ft: 937 corp: 243/11033b lim: 4096 exec/s: 769693 rss: 42Mb L: 9/133 MS: 2 EraseBytes-ChangeBinInt-
#71928704	REDUCE cov: 449 ft: 937 corp: 243/11032b lim: 4096 exec/s: 773426 rss: 42Mb L: 94/133 MS: 1 EraseBytes-
#77100552	REDUCE cov: 449 ft: 937 corp: 243/11030b lim: 4096 exec/s: 771005 rss: 42Mb L: 92/133 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#79893000	REDUCE cov: 449 ft: 937 corp: 243/11026b lim: 4096 exec/s: 768201 rss: 42Mb L: 91/133 MS: 3 ChangeASCIIInt-ChangeBit-EraseBytes-
#84420045	REDUCE cov: 449 ft: 937 corp: 243/11022b lim: 4096 exec/s: 767454 rss: 42Mb L: 46/133 MS: 5 CMP-EraseBytes-CrossOver-InsertByte-ChangeByte- DE: "\001\000\000\002"-
#91311616	REDUCE cov: 449 ft: 937 corp: 243/11020b lim: 4096 exec/s: 767324 rss: 42Mb L: 90/133 MS: 1 EraseBytes-
#92224521	DONE   cov: 449 ft: 937 corp: 243/11020b lim: 4096 exec/s: 762186 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\022" # Uses: 151535
"\012\003" # Uses: 157548
"\001\000\000\000\000\000\000\014" # Uses: 151254
"\001\000\000\031" # Uses: 156146
"\000\000\000\000\000\000\000," # Uses: 151232
"\000\000\000\000\000\000\000\000" # Uses: 150868
"\037\000\000\020" # Uses: 156409
"\201\000\000\034" # Uses: 155800
"\000\000\000\006" # Uses: 155825
"\000\000\000\003" # Uses: 156247
"\377\377" # Uses: 157377
"\002\000\000\000\000\000\000\000" # Uses: 150483
"*p" # Uses: 156519
"\002\000" # Uses: 156999
"\001\006" # Uses: 156433
"\001\000" # Uses: 156346
"\001\000\000\000\000\000\000V" # Uses: 151201
"\003\000\000@" # Uses: 155343
"\201\000\000\004" # Uses: 156151
"\000\002" # Uses: 156939
"\001\000\000\000\000\000\000\010" # Uses: 150331
"*\003" # Uses: 157445
".\000\000\300" # Uses: 154976
"\001\000\000\000\000\000\000\000" # Uses: 151022
"\000\000\000\200" # Uses: 155439
"\023\000\000\000\000\000\000\000" # Uses: 151097
"!\000\000\020" # Uses: 155720
"\000\000\000\000\000\000\000\013" # Uses: 150459
"\200\000\000\025" # Uses: 156048
"/\000\000\000\000\000\000\000" # Uses: 150418
"3\000\000\000\000\000\000\000" # Uses: 150676
"\000\000" # Uses: 156245
"\015\000\000\300" # Uses: 155309
".\003" # Uses: 156975
"\020\000\000 " # Uses: 156049
"\377\377\377\377\377\377\377\377" # Uses: 150559
"\001\000\000\000" # Uses: 155764
"\377\377\377\001" # Uses: 156019
"\002\004" # Uses: 155854
";\003" # Uses: 155040
"^\000\000\000\000\000\000\000" # Uses: 148275
"`\000\000\000\000\000\000\000" # Uses: 148039
"\000\000\000\000\000\000\000\002" # Uses: 147420
"\037\000\000\000\000\000\000\000" # Uses: 147546
"0\000" # Uses: 153028
",*" # Uses: 151492
"0\010" # Uses: 149727
"\006\001" # Uses: 148546
"\377\377\377\377\377\377\377\037" # Uses: 141388
"\001\000\000\006" # Uses: 129979
"\021\000\000\000\000\000\000\000" # Uses: 119758
"\031\347" # Uses: 102740
"\037\000\000\340" # Uses: 41116
"\001\000\000\002" # Uses: 12496
###### End of recommended dictionary. ######
Done 92224521 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.gIRtNZexeK corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.f1rbQ8iFjm corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\252\252\252\252\252\252\252" # Uses: 7666
"\351\000\000\000\000\000\000\000" # Uses: 7844
"?\000\000\000\000\000\000\000" # Uses: 7813
"\377\377\000h" # Uses: 7845
"\013\000" # Uses: 7755
"3333333\003" # Uses: 7780
"\001\000\000\000\000\000\000\037" # Uses: 7701
"1\0350\033\006\003U\004\003\014\024test inte \000\000\020iate ca" # Uses: 7741
"\000\000\000\000\000\000\000\004" # Uses: 7515
"\000\000\000\000\000\000\000\017" # Uses: 7784
"U\035$" # Uses: 7779
"\032\000\000\000" # Uses: 7691
"U\035:" # Uses: 7702
"U\035\023" # Uses: 7741
"\361\377\037\000\000\000\000\000" # Uses: 7793
"\177\000\000\000" # Uses: 7630
"\020\000" # Uses: 7691
"\000\000\000\000\000\000\001\360" # Uses: 7730
"\000\000\000\011" # Uses: 7677
"\341\001\000\000\000\000\000\000" # Uses: 7757
"U\035\013" # Uses: 7469
"1\0350\033\006\003U\004\003\014\024tes\016\000\000\000\000\000\000\000ediate ca" # Uses: 7521
"\201\001\000\000\000\000\000\000" # Uses: 7419
"\025\000\000@" # Uses: 7296
"+\006\001" # Uses: 7360
"U\025\037" # Uses: 7440
"\377\377\377\377\377\377~\221" # Uses: 7333
"\000\000\000\014" # Uses: 7451
"U\035%" # Uses: 7315
"\000\000\000\000\000\000\000\020" # Uses: 7389
"\377\377" # Uses: 7401
"\000\000\000\200" # Uses: 7451
"\000\000\000\201" # Uses: 7355
"\377\377\377\377\377\377\377d" # Uses: 7245
"\001\316" # Uses: 7377
"http://example.co`/foo.crl" # Uses: 7268
"\246\000\000\000\000\000\000\000" # Uses: 7382
"\007\001\000\000\000\000\000\000" # Uses: 7248
"\001\000" # Uses: 7499
"\000\030" # Uses: 7142
"\000\000\000\000\000\000\000\003" # Uses: 7097
"\373\000\000\000\000\000\000\000" # Uses: 7053
",\006\000\000\000\000\000\000" # Uses: 7022
"\377\377\377\377\377\377\377\345" # Uses: 7005
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 *\3278)\010b\016\333\340G\007\366f\014\310\232M\202Ir=\314\256\241\245\326\236\030}Mt\266" # Uses: 7035
"\001\000\000\000\000\000\000\002" # Uses: 6840
"\352\001\000\000" # Uses: 6734
"\377\377\377\013" # Uses: 6968
"\300\000\000\013" # Uses: 6891
"\000\000\000\000\000\000\002\346" # Uses: 6725
"\377\377\377\377\377\377\000V" # Uses: 6641
"\001\020" # Uses: 6805
"\025\000\000\000" # Uses: 6681
"\373\000\000\000" # Uses: 6717
"\001\031" # Uses: 6773
"\377\377\377\377\377\377\377\002" # Uses: 6566
"\301\000\000\031" # Uses: 6430
"\000\006" # Uses: 6349
"\023\000\000\000\000\000\000\000" # Uses: 6424
"(\000" # Uses: 6250
"\377\005" # Uses: 6160
"'\000" # Uses: 6082
"\377\377\377\377\377\377\000\360" # Uses: 5871
"\000\000\000\000\000\000\0017" # Uses: 5767
"\000\000\377\376" # Uses: 5560
"\377\376" # Uses: 5433
"\023\000\000\000" # Uses: 5457
"\375\320" # Uses: 5098
"h\001\000\000\000\000\000\000" # Uses: 4719
"S\035\037" # Uses: 4318
"\377\027" # Uses: 3963
"\000\000\000\000\000\000\001b" # Uses: 3921
"\377\023" # Uses: 3618
"\201\000" # Uses: 3217
"\017\000\000\000\000\000\000\000" # Uses: 2754
"1\0350\033\006\003U\004\003\014\024t!st intermediate ca" # Uses: 2283
"\001\000\000\000\000\000\000\003" # Uses: 1924
"1\0350\033\006\003U\004\003\014\024tes| intermediate ca" # Uses: 1815
###### End of recommended dictionary. ######
Done 12416241 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.f1rbQ8iFjm corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.IPWwrEQdoU corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"/\000\000\000\000\000\000\000" # Uses: 11121
"ContentTy" # Uses: 11133
"BlockedSPK" # Uses: 11263
"\377\377\377\377\377\377\377\034" # Uses: 11095
"\000\000\000\000\000\000\000\242" # Uses: 11242
"`\000\000\000\000\000\000\000" # Uses: 11156
"\237\377\377\377" # Uses: 10823
"\377\377\377\370" # Uses: 11046
"1\000\000\000" # Uses: 10665
"rsionFrom" # Uses: 10780
"DeltaFzom" # Uses: 10760
"\001\000\000\005" # Uses: 10944
"\367\377\377\377" # Uses: 10682
"\377\377\377\000" # Uses: 10643
"O\000\000\000\000\000\000\000" # Uses: 10681
"\377\012" # Uses: 10710
"\377\377\377\377\377\377\377F" # Uses: 10566
"C`ntentTyp" # Uses: 10318
"\210\000\000\000" # Uses: 10234
"Blocked" # Uses: 10126
"ContentTxp" # Uses: 9907
"\360\377\377\377" # Uses: 9881
"\025\000" # Uses: 9816
"Versyon" # Uses: 9382
"\377\377\377\177\000\000\000\000" # Uses: 9523
"\034\000\000\000\000\000\000\000" # Uses: 9179
"\371\377\377\377" # Uses: 9001
"\377\032" # Uses: 9000
"iPKi" # Uses: 8985
"\260\374\316x\301fN)5D\301C\343\322h\237r?[nc\027\020~\026=\"\272\200iyJ" # Uses: 8751
"\376\377\377\370" # Uses: 8704
"\034\000\000\000" # Uses: 8689
"\206\000\000\000" # Uses: 8638
"\225\000\000\000\000\000\000\000" # Uses: 8677
"{\000\000\000\000\000\000\000" # Uses: 8615
"\372\377\377\377" # Uses: 8061
"2\000" # Uses: 7950
"\377\377\377\377\377\377\000R" # Uses: 7867
"\233\002\000\000" # Uses: 7870
"\0012" # Uses: 7423
"\377\377\377\377\377\377\377\"" # Uses: 7141
"|\000\000\000\000\000\000\000" # Uses: 7157
"\377\377\377\022" # Uses: 7199
"5!\3437\210*\000\000" # Uses: 7221
"\021\000\000\000\000\000\000\000" # Uses: 7158
"\\]\000\000\000\000\000\000" # Uses: 7177
"Snce" # Uses: 7182
"\001\000\000\000\000\000\001\313" # Uses: 7091
"\004\000" # Uses: 7137
"\000\000\000\335" # Uses: 6928
"ContentTMype" # Uses: 7090
"\376\377\377\364" # Uses: 6226
"\377\377\377\011" # Uses: 5600
"BlocpedSPK" # Uses: 5470
"\000\000\000\000\000\000\000l" # Uses: 5404
"\001\000\000\000\000\000\000\000" # Uses: 5078
"\377\377\377\377\377\377\377G" # Uses: 5074
"\000\242" # Uses: 4823
"\001\000\000\000\000\000\000#" # Uses: 4767
"\013\000\000\000" # Uses: 4653
"\027\000\000\000" # Uses: 4679
"BlockedS" # Uses: 4580
"\013\314\314\313" # Uses: 4190
"\020\000\000\000\000\000\000\000" # Uses: 3912
"\377\377\377\012" # Uses: 3467
"\000\000\000\000\000\000\000\251" # Uses: 2659
"\007\000" # Uses: 2607
"\377\377\377\377~\377\377\377" # Uses: 2330
"\224\000\000\000\000\000\000\000" # Uses: 1314
"\014\000\000\000\000\000\000\000" # Uses: 1317
"\000\000\000\200\000\000\000\000" # Uses: 1197
"\001\000\000\000\000\000\000:" # Uses: 979
"\377\377\377T" # Uses: 959
"\027\000" # Uses: 1031
"\377\377\377\377\377\377\377\003" # Uses: 892
"\032\000" # Uses: 799
"c\000\000\000\000\000\000\000" # Uses: 519
"\210\375\377\377" # Uses: 202
###### End of recommended dictionary. ######
Done 28072272 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.IPWwrEQdoU corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.69R0JXFPOW corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\021\000\000\000\000\000\000\000" # Uses: 4027
"n0 -" # Uses: 3918
"\377\377\377\006" # Uses: 4030
"\000404" # Uses: 3922
"\001\000\000\000\000\000\000\006" # Uses: 3871
"\000\000\000\000\000\000\000\006" # Uses: 3793
"\001\000\000\000\000\000\000\001" # Uses: 3888
"\376\320" # Uses: 3801
"\001\000\375\320" # Uses: 3914
"\377\001" # Uses: 3744
"\275\013" # Uses: 3701
"\001\000\375\370" # Uses: 3849
"/\377\000\000" # Uses: 3584
"~\377\377\377\377\377\377\377" # Uses: 3518
"\001\0000\002" # Uses: 3632
"\377\37711" # Uses: 3591
"\016\000\000\000" # Uses: 3547
",\001\000\000" # Uses: 3444
"\001\003" # Uses: 3406
"\001\000\000\000\000\000\000\005" # Uses: 3436
"\022\000\000\000\000\000\000\000" # Uses: 3419
"\001\200" # Uses: 3517
"\3771" # Uses: 3475
"\377\377\374\320" # Uses: 3360
"\2250\000\000" # Uses: 3320
"\376r\000\000" # Uses: 3147
"\001\000\000\000\000\000\000\023" # Uses: 3047
"\001\000I\003" # Uses: 2989
"\010\000\000@" # Uses: 3025
"\361\375\000\000" # Uses: 2933
"?\000\000\011" # Uses: 2911
"\212\213\000\000" # Uses: 2803
"\200\000\000\000" # Uses: 2816
"\016\000" # Uses: 2890
"\027\030\030\030" # Uses: 2772
"\377\377" # Uses: 2680
"\000\000\000\007" # Uses: 2390
"x\000\000\000\000\000\000\000" # Uses: 2390
"\035\000" # Uses: 2427
"\376\376" # Uses: 2394
" \376" # Uses: 2330
"\000+" # Uses: 2236
"\377\377\377\377\377\377\377\000" # Uses: 2141
"\002\000\000@" # Uses: 2174
"\001\000\000\000\000\000\000V" # Uses: 2147
"\001\000\000\200" # Uses: 2071
"\374\320" # Uses: 1907
"\030\017" # Uses: 1889
"\010\000\000\000\000\000\000\000" # Uses: 1750
"\000\000\000\000\000\000\000." # Uses: 1746
"\013\000\000\000\000\000\000\000" # Uses: 1804
"\003\002" # Uses: 1754
"%-" # Uses: 1756
"\005\006" # Uses: 1651
"\000\000\000\000\000\000\001J" # Uses: 1527
"\001\000\034=" # Uses: 1484
"/\224" # Uses: 1513
"\375\377" # Uses: 1458
"\3467" # Uses: 1405
"\242\225" # Uses: 1439
"I\001\000\000" # Uses: 1519
"\377\377 \003" # Uses: 1403
"\001\004" # Uses: 1326
"m+\000\000" # Uses: 1355
"\006\000" # Uses: 1250
"\317\375\000\000" # Uses: 1118
"\011\000\000\000\000\000\000\000" # Uses: 898
"\236\374" # Uses: 934
"\377\377\377\377\377\377\377/" # Uses: 733
"\000\000\000\000\000\000\000\200" # Uses: 745
"\377\377\374\360" # Uses: 649
"\000\000\000\000\000\000\000\033" # Uses: 421
"\000\000\"," # Uses: 436
"\000\000\000\000\000\000\0003" # Uses: 319
"\003\000\000\000" # Uses: 308
"\3202" # Uses: 243
"\000\000\000\022" # Uses: 236
"\223\000\000\000\000\000\000\000" # Uses: 10
###### End of recommended dictionary. ######
Done 7301880 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.69R0JXFPOW corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.PNamdpRjPC corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 64
```
#1959591	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31606 rss: 42Mb L: 492/656 MS: 5 ShuffleBytes-InsertByte-ChangeBit-PersAutoDict-EraseBytes- DE: "sh"-
#1959832	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31610 rss: 42Mb L: 44/656 MS: 1 EraseBytes-
#1959840	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31610 rss: 42Mb L: 72/656 MS: 3 CMP-ChangeByte-EraseBytes- DE: "15h"-
#1960186	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31615 rss: 42Mb L: 51/656 MS: 1 EraseBytes-
#1960445	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31620 rss: 42Mb L: 353/656 MS: 4 ShuffleBytes-ShuffleBytes-ChangeBit-EraseBytes-
#1960947	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31628 rss: 42Mb L: 87/656 MS: 2 ChangeASCIIInt-EraseBytes-
#1961413	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31635 rss: 42Mb L: 260/656 MS: 1 EraseBytes-
#1961589	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31638 rss: 42Mb L: 4/656 MS: 1 EraseBytes-
#1961725	REDUCE cov: 2130 ft: 13877 corp: 3340/469Kb lim: 657 exec/s: 31640 rss: 42Mb L: 435/656 MS: 1 CrossOver-
#1961838	REDUCE cov: 2130 ft: 13877 corp: 3340/468Kb lim: 657 exec/s: 31642 rss: 42Mb L: 154/656 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#1962282	REDUCE cov: 2130 ft: 13877 corp: 3340/468Kb lim: 657 exec/s: 31649 rss: 42Mb L: 25/656 MS: 4 EraseBytes-CopyPart-ChangeByte-EraseBytes-
#1962948	REDUCE cov: 2130 ft: 13877 corp: 3340/468Kb lim: 657 exec/s: 31660 rss: 42Mb L: 424/656 MS: 1 EraseBytes-
#1963285	REDUCE cov: 2130 ft: 13877 corp: 3340/468Kb lim: 657 exec/s: 31665 rss: 42Mb L: 43/656 MS: 2 ChangeBinInt-EraseBytes-
#1963618	REDUCE cov: 2130 ft: 13877 corp: 3340/468Kb lim: 657 exec/s: 31671 rss: 42Mb L: 109/656 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#1963996	NEW    cov: 2130 ft: 13879 corp: 3341/469Kb lim: 657 exec/s: 31677 rss: 42Mb L: 388/656 MS: 3 CMP-ChangeBit-CopyPart- DE: "127.0.0.5"-
#1964166	NEW    cov: 2130 ft: 13880 corp: 3342/469Kb lim: 657 exec/s: 31680 rss: 42Mb L: 546/656 MS: 5 ChangeBinInt-ShuffleBytes-ChangeBit-ChangeByte-CopyPart-
#1964287	REDUCE cov: 2130 ft: 13880 corp: 3342/469Kb lim: 657 exec/s: 31682 rss: 42Mb L: 237/656 MS: 1 EraseBytes-
#1964293	REDUCE cov: 2130 ft: 13880 corp: 3342/469Kb lim: 657 exec/s: 31682 rss: 42Mb L: 268/656 MS: 1 EraseBytes-
#1964363	NEW    cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31683 rss: 42Mb L: 386/656 MS: 5 InsertRepeatedBytes-ChangeByte-InsertByte-ShuffleBytes-CrossOver-
#1964484	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31685 rss: 42Mb L: 67/656 MS: 1 EraseBytes-
#1964765	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31689 rss: 42Mb L: 419/656 MS: 1 EraseBytes-
#1965218	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31697 rss: 42Mb L: 14/656 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "11"-
#1965310	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31698 rss: 42Mb L: 30/656 MS: 2 EraseBytes-ChangeBinInt-
#1965346	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31699 rss: 42Mb L: 29/656 MS: 1 EraseBytes-
#1965884	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31707 rss: 42Mb L: 65/656 MS: 3 CrossOver-ChangeASCIIInt-EraseBytes-
#1966162	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31712 rss: 42Mb L: 83/656 MS: 3 ChangeBinInt-ChangeBinInt-EraseBytes-
#1966373	REDUCE cov: 2130 ft: 13885 corp: 3343/469Kb lim: 657 exec/s: 31715 rss: 42Mb L: 38/656 MS: 1 EraseBytes-
#1966570	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31718 rss: 42Mb L: 98/656 MS: 2 CopyPart-CopyPart-
#1966632	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31719 rss: 42Mb L: 180/656 MS: 2 InsertByte-EraseBytes-
#1966728	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31721 rss: 42Mb L: 32/656 MS: 1 EraseBytes-
#1966834	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31723 rss: 42Mb L: 15/656 MS: 1 EraseBytes-
#1966940	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31724 rss: 42Mb L: 99/656 MS: 1 EraseBytes-
#1967327	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31731 rss: 42Mb L: 71/656 MS: 2 ChangeByte-EraseBytes-
#1967393	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31732 rss: 42Mb L: 22/656 MS: 1 EraseBytes-
#1967524	REDUCE cov: 2130 ft: 13886 corp: 3344/469Kb lim: 657 exec/s: 31734 rss: 42Mb L: 60/656 MS: 1 EraseBytes-
#1967746	NEW    cov: 2130 ft: 13887 corp: 3345/470Kb lim: 657 exec/s: 31737 rss: 42Mb L: 648/656 MS: 2 CopyPart-InsertRepeatedBytes-
#1968187	REDUCE cov: 2130 ft: 13887 corp: 3345/470Kb lim: 657 exec/s: 31744 rss: 42Mb L: 48/656 MS: 1 EraseBytes-
#1968209	REDUCE cov: 2130 ft: 13887 corp: 3345/470Kb lim: 657 exec/s: 31745 rss: 42Mb L: 103/656 MS: 2 EraseBytes-InsertByte-
#1968310	REDUCE cov: 2130 ft: 13887 corp: 3345/470Kb lim: 657 exec/s: 31746 rss: 42Mb L: 97/656 MS: 1 EraseBytes-
#1968427	REDUCE cov: 2130 ft: 13887 corp: 3345/470Kb lim: 657 exec/s: 31748 rss: 42Mb L: 122/656 MS: 2 ChangeASCIIInt-EraseBytes-
#1968824	REDUCE cov: 2130 ft: 13887 corp: 3345/470Kb lim: 657 exec/s: 31755 rss: 42Mb L: 33/656 MS: 2 CopyPart-EraseBytes-
#1969205	NEW    cov: 2130 ft: 13888 corp: 3346/470Kb lim: 657 exec/s: 31761 rss: 42Mb L: 221/656 MS: 1 CrossOver-
#1969225	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31761 rss: 42Mb L: 530/656 MS: 5 CrossOver-PersAutoDict-InsertByte-ChangeASCIIInt-CopyPart- DE: "\001\000\000\000\000\000\000\010"-
#1969832	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31771 rss: 42Mb L: 111/656 MS: 2 InsertByte-EraseBytes-
#1970619	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31784 rss: 42Mb L: 83/656 MS: 2 ChangeBit-EraseBytes-
#1970701	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31785 rss: 42Mb L: 137/656 MS: 2 ShuffleBytes-EraseBytes-
#1970767	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31786 rss: 42Mb L: 19/656 MS: 1 EraseBytes-
#1971119	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31792 rss: 42Mb L: 295/656 MS: 2 CrossOver-EraseBytes-

thread '<unnamed>' (5528) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5528== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 5 InsertRepeatedBytes-EraseBytes-CrossOver-PersAutoDict-CopyPart- DE: "\000\000\000\000\000\000\000\025"-; base unit: 73f1b4b38300852147d11409a522cc6f65dc716a
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-d5797fc7d843287be67096b8783fcae1808e03ba

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-d5797fc7d843287be67096b8783fcae1808e03ba

Output of `std::fmt::Debug`:

	[53, 49, 50, 55, 46, 48, 207, 48, 98, 51, 101, 48, 10, 49, 50, 53, 32, 46, 195, 179, 195, 179, 46, 120, 110, 45, 45, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 61, 119, 119, 119, 119, 119, 119, 119, 119, 119, 116, 0, 115, 0, 0, 29, 44, 120, 110, 45, 45, 102, 205, 143, 86, 86, 86, 86, 90, 86, 86, 86, 86, 86, 86, 86, 86, 86, 86, 86, 102, 116, 120, 101, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 105, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 105, 105, 105, 105, 105, 105, 105, 105, 105, 119, 119, 119, 119, 119, 119, 105, 105, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 0, 0, 0, 0, 0, 0, 0, 21, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 117, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 105, 105, 105, 105, 105, 105, 105, 105, 105, 119, 119, 119, 119, 119, 119, 105, 105, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 0, 0, 0, 0, 0, 0, 0, 21, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 37, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 86, 102, 116, 116, 50, 120, 101, 122, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 60, 45, 49, 50, 51, 109, 65, 35, 46, 0, 0, 0, 49, 111, 0, 0, 0, 145, 54, 44, 157]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-d5797fc7d843287be67096b8783fcae1808e03ba

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-d5797fc7d843287be67096b8783fcae1808e03ba

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.PNamdpRjPC corpus/dns_hosts_parse`
```
reasons:
```
16633-#1970767	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31786 rss: 42Mb L: 19/656 MS: 1 EraseBytes-
16634-#1971119	REDUCE cov: 2130 ft: 13890 corp: 3347/471Kb lim: 657 exec/s: 31792 rss: 42Mb L: 295/656 MS: 2 CrossOver-EraseBytes-
16635-
16636:thread '<unnamed>' (5528) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
16637-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
16638-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
16639-==5528== ERROR: libFuzzer: deadly signal
16640-NOTE: libFuzzer has rudimentary signal handlers.
16641-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
16642-SUMMARY: libFuzzer: deadly signal
16643-MS: 5 InsertRepeatedBytes-EraseBytes-CrossOver-PersAutoDict-CopyPart- DE: "\000\000\000\000\000\000\000\025"-; base unit: 73f1b4b38300852147d11409a522cc6f65dc716a
16644-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-d5797fc7d843287be67096b8783fcae1808e03ba
16645-
16646-────────────────────────────────────────────────────────────────────────────────
16647-
16648-Failing input:
16649-
16650-	artifacts/dns_hosts_parse/crash-d5797fc7d843287be67096b8783fcae1808e03ba
16651-
16652-Output of `std::fmt::Debug`:
16653-
16654-	[53, 49, 50, 55, 46, 48, 207, 48, 98, 51, 101, 48, 10, 49, 50, 53, 32, 46, 195, 179, 195, 179, 46, 120, 110, 45, 45, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 61, 119, 119, 119, 119, 119, 119, 119, 119, 119, 116, 0, 115, 0, 0, 29, 44, 120, 110, 45, 45, 102, 205, 143, 86, 86, 86, 86, 90, 86, 86, 86, 86, 86, 86, 86, 86, 86, 86, 86, 102, 116, 120, 101, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 105, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 105, 105, 105, 105, 105, 105, 105, 105, 105, 119, 119, 119, 119, 119, 119, 105, 105, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 0, 0, 0, 0, 0, 0, 0, 21, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 117, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 119, 105, 105, 105, 105, 105, 105, 105, 105, 105, 119, 119, 119, 119, 119, 119, 105, 105, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 0, 0, 0, 0, 0, 0, 0, 21, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 37, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 62, 86, 102, 116, 116, 50, 120, 101, 122, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 90, 60, 45, 49, 50, 51, 109, 65, 35, 46, 0, 0, 0, 49, 111, 0, 0, 0, 145, 54, 44, 157]
16655-
16656-Reproduce with:
16657-
16658-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-d5797fc7d843287be67096b8783fcae1808e03ba
16659-
16660-Minimize test case with:
16661-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.IL4iqU6WRj corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#279195	REDUCE cov: 44 ft: 64 corp: 23/496b lim: 2595 exec/s: 0 rss: 42Mb L: 109/109 MS: 4 EraseBytes-ChangeByte-ChangeByte-ChangeBinInt-
#304948	REDUCE cov: 44 ft: 64 corp: 23/494b lim: 2848 exec/s: 0 rss: 42Mb L: 25/109 MS: 3 EraseBytes-ChangeByte-CrossOver-
#306120	REDUCE cov: 44 ft: 64 corp: 23/491b lim: 2859 exec/s: 0 rss: 42Mb L: 22/109 MS: 2 InsertByte-EraseBytes-
#316393	REDUCE cov: 44 ft: 64 corp: 23/490b lim: 2958 exec/s: 0 rss: 42Mb L: 44/109 MS: 3 ChangeByte-EraseBytes-ChangeBinInt-
#323459	REDUCE cov: 44 ft: 64 corp: 23/489b lim: 3024 exec/s: 0 rss: 42Mb L: 21/109 MS: 1 EraseBytes-
#339666	REDUCE cov: 44 ft: 64 corp: 23/487b lim: 3178 exec/s: 0 rss: 42Mb L: 42/109 MS: 2 ChangeBit-EraseBytes-
#351139	REDUCE cov: 44 ft: 64 corp: 23/486b lim: 3288 exec/s: 0 rss: 42Mb L: 20/109 MS: 3 EraseBytes-InsertByte-ChangeBinInt-
#354189	REDUCE cov: 44 ft: 64 corp: 23/483b lim: 3310 exec/s: 0 rss: 42Mb L: 39/109 MS: 5 CrossOver-ChangeBit-ChangeBinInt-EraseBytes-EraseBytes-
#368656	REDUCE cov: 44 ft: 64 corp: 23/481b lim: 3453 exec/s: 0 rss: 42Mb L: 14/109 MS: 2 CrossOver-EraseBytes-
#377778	REDUCE cov: 44 ft: 64 corp: 23/480b lim: 3541 exec/s: 0 rss: 42Mb L: 38/109 MS: 2 EraseBytes-CopyPart-
#418354	REDUCE cov: 44 ft: 64 corp: 23/479b lim: 3937 exec/s: 0 rss: 42Mb L: 37/109 MS: 1 EraseBytes-
#649338	REDUCE cov: 44 ft: 64 corp: 23/477b lim: 4096 exec/s: 0 rss: 42Mb L: 31/109 MS: 4 PersAutoDict-CMP-EraseBytes-CopyPart- DE: "\001\000\000\000"-"\001\000"-
#792688	REDUCE cov: 44 ft: 64 corp: 23/476b lim: 4096 exec/s: 0 rss: 42Mb L: 108/108 MS: 5 ChangeByte-ShuffleBytes-ShuffleBytes-ChangeByte-EraseBytes-
#794456	REDUCE cov: 44 ft: 64 corp: 23/475b lim: 4096 exec/s: 0 rss: 42Mb L: 61/108 MS: 3 CrossOver-EraseBytes-CrossOver-
#801457	REDUCE cov: 44 ft: 64 corp: 23/473b lim: 4096 exec/s: 0 rss: 42Mb L: 59/108 MS: 1 EraseBytes-
#805803	REDUCE cov: 44 ft: 64 corp: 23/472b lim: 4096 exec/s: 0 rss: 42Mb L: 58/108 MS: 1 EraseBytes-
#818672	REDUCE cov: 44 ft: 64 corp: 23/471b lim: 4096 exec/s: 0 rss: 42Mb L: 36/108 MS: 4 CrossOver-EraseBytes-ChangeBit-ChangeBinInt-
#860779	REDUCE cov: 44 ft: 64 corp: 23/470b lim: 4096 exec/s: 0 rss: 42Mb L: 25/108 MS: 2 ShuffleBytes-EraseBytes-
#894526	REDUCE cov: 44 ft: 64 corp: 23/469b lim: 4096 exec/s: 0 rss: 42Mb L: 107/107 MS: 2 EraseBytes-CopyPart-
#910603	REDUCE cov: 44 ft: 64 corp: 23/467b lim: 4096 exec/s: 0 rss: 42Mb L: 105/105 MS: 2 ShuffleBytes-EraseBytes-
#932261	REDUCE cov: 44 ft: 64 corp: 23/466b lim: 4096 exec/s: 0 rss: 42Mb L: 35/105 MS: 3 InsertByte-ChangeBinInt-EraseBytes-
#957527	REDUCE cov: 44 ft: 64 corp: 23/465b lim: 4096 exec/s: 0 rss: 42Mb L: 57/105 MS: 1 EraseBytes-
#1025645	REDUCE cov: 44 ft: 64 corp: 23/461b lim: 4096 exec/s: 0 rss: 42Mb L: 21/105 MS: 3 CrossOver-ChangeBit-EraseBytes-
#1028641	REDUCE cov: 44 ft: 64 corp: 23/460b lim: 4096 exec/s: 0 rss: 42Mb L: 20/105 MS: 1 EraseBytes-
#1086594	REDUCE cov: 44 ft: 64 corp: 23/459b lim: 4096 exec/s: 0 rss: 42Mb L: 19/105 MS: 3 EraseBytes-ChangeBit-CrossOver-
#1151186	REDUCE cov: 44 ft: 64 corp: 23/458b lim: 4096 exec/s: 0 rss: 42Mb L: 34/105 MS: 2 ChangeBit-EraseBytes-
#1200547	REDUCE cov: 44 ft: 64 corp: 23/457b lim: 4096 exec/s: 0 rss: 42Mb L: 19/105 MS: 1 EraseBytes-
#1272061	REDUCE cov: 44 ft: 64 corp: 23/455b lim: 4096 exec/s: 0 rss: 42Mb L: 17/105 MS: 4 ChangeBinInt-EraseBytes-ChangeBit-CopyPart-
#1292093	REDUCE cov: 44 ft: 64 corp: 23/454b lim: 4096 exec/s: 0 rss: 42Mb L: 56/105 MS: 2 ChangeBit-EraseBytes-
#1318701	REDUCE cov: 44 ft: 64 corp: 23/453b lim: 4096 exec/s: 0 rss: 42Mb L: 55/105 MS: 3 PersAutoDict-PersAutoDict-EraseBytes- DE: "\001\000"-"\001\000\000\000"-
#1401200	REDUCE cov: 44 ft: 64 corp: 23/451b lim: 4096 exec/s: 0 rss: 42Mb L: 53/105 MS: 4 ShuffleBytes-PersAutoDict-CopyPart-EraseBytes- DE: "\001\000\000\000"-
#1633517	REDUCE cov: 44 ft: 64 corp: 23/450b lim: 4096 exec/s: 0 rss: 42Mb L: 104/104 MS: 2 EraseBytes-CMP- DE: "\001\000"-
#1791704	REDUCE cov: 44 ft: 64 corp: 23/448b lim: 4096 exec/s: 0 rss: 42Mb L: 102/102 MS: 2 EraseBytes-CrossOver-
#1953531	REDUCE cov: 44 ft: 64 corp: 23/447b lim: 4096 exec/s: 0 rss: 42Mb L: 101/101 MS: 2 ChangeBit-EraseBytes-
#2018142	REDUCE cov: 44 ft: 64 corp: 23/446b lim: 4096 exec/s: 0 rss: 42Mb L: 100/100 MS: 1 EraseBytes-
#2256904	REDUCE cov: 44 ft: 64 corp: 23/445b lim: 4096 exec/s: 0 rss: 42Mb L: 52/100 MS: 2 CopyPart-EraseBytes-
#2548550	REDUCE cov: 44 ft: 64 corp: 23/444b lim: 4096 exec/s: 2548550 rss: 42Mb L: 51/100 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#2578959	REDUCE cov: 44 ft: 64 corp: 23/443b lim: 4096 exec/s: 2578959 rss: 42Mb L: 99/99 MS: 4 ShuffleBytes-ChangeASCIIInt-InsertRepeatedBytes-EraseBytes-
#2862172	REDUCE cov: 44 ft: 64 corp: 23/441b lim: 4096 exec/s: 2862172 rss: 42Mb L: 97/97 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#2920698	REDUCE cov: 44 ft: 64 corp: 23/440b lim: 4096 exec/s: 2920698 rss: 42Mb L: 96/96 MS: 1 EraseBytes-
#3031906	REDUCE cov: 44 ft: 64 corp: 23/439b lim: 4096 exec/s: 3031906 rss: 42Mb L: 50/96 MS: 3 ChangeBit-CrossOver-EraseBytes-
#3081438	REDUCE cov: 44 ft: 64 corp: 23/435b lim: 4096 exec/s: 3081438 rss: 42Mb L: 92/92 MS: 2 EraseBytes-CopyPart-
#3178580	REDUCE cov: 44 ft: 64 corp: 23/434b lim: 4096 exec/s: 3178580 rss: 42Mb L: 33/92 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#3206741	REDUCE cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 3206741 rss: 42Mb L: 91/91 MS: 1 EraseBytes-
#3264595	REDUCE cov: 44 ft: 64 corp: 23/427b lim: 4096 exec/s: 3264595 rss: 42Mb L: 25/91 MS: 4 CopyPart-CopyPart-CrossOver-EraseBytes-
#3346163	REDUCE cov: 44 ft: 64 corp: 23/426b lim: 4096 exec/s: 3346163 rss: 42Mb L: 49/91 MS: 3 ChangeASCIIInt-EraseBytes-CopyPart-
#3370839	REDUCE cov: 44 ft: 64 corp: 23/425b lim: 4096 exec/s: 3370839 rss: 42Mb L: 48/91 MS: 1 EraseBytes-
#3535822	REDUCE cov: 44 ft: 64 corp: 23/422b lim: 4096 exec/s: 3535822 rss: 42Mb L: 88/88 MS: 3 EraseBytes-PersAutoDict-CopyPart- DE: "\001\000"-
#3718602	REDUCE cov: 44 ft: 64 corp: 23/421b lim: 4096 exec/s: 3718602 rss: 42Mb L: 87/87 MS: 5 ChangeBinInt-ChangeBit-CopyPart-ChangeByte-EraseBytes-
#3756276	REDUCE cov: 44 ft: 64 corp: 23/420b lim: 4096 exec/s: 3756276 rss: 42Mb L: 32/87 MS: 4 CopyPart-ChangeBit-PersAutoDict-EraseBytes- DE: "\001\000"-
#3864175	REDUCE cov: 44 ft: 64 corp: 23/419b lim: 4096 exec/s: 3864175 rss: 42Mb L: 47/87 MS: 4 CopyPart-ChangeBinInt-EraseBytes-InsertByte-
#4120409	REDUCE cov: 44 ft: 64 corp: 23/418b lim: 4096 exec/s: 4120409 rss: 42Mb L: 31/87 MS: 4 EraseBytes-ChangeByte-ChangeBit-CopyPart-
#4245978	REDUCE cov: 44 ft: 64 corp: 23/417b lim: 4096 exec/s: 4245978 rss: 42Mb L: 30/87 MS: 4 CopyPart-PersAutoDict-EraseBytes-CopyPart- DE: "\001\000"-
#4422772	REDUCE cov: 44 ft: 64 corp: 23/415b lim: 4096 exec/s: 4422772 rss: 42Mb L: 23/87 MS: 4 CrossOver-InsertByte-ChangeBinInt-EraseBytes-
#4539698	REDUCE cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 4539698 rss: 42Mb L: 86/86 MS: 1 EraseBytes-
#4650561	REDUCE cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 2325280 rss: 42Mb L: 84/84 MS: 2 CopyPart-EraseBytes-
#4849083	REDUCE cov: 44 ft: 64 corp: 23/411b lim: 4096 exec/s: 2424541 rss: 42Mb L: 46/84 MS: 2 EraseBytes-CopyPart-
#4970679	REDUCE cov: 44 ft: 64 corp: 23/410b lim: 4096 exec/s: 2485339 rss: 42Mb L: 83/83 MS: 1 EraseBytes-
#5445771	REDUCE cov: 44 ft: 64 corp: 23/409b lim: 4096 exec/s: 2722885 rss: 42Mb L: 29/83 MS: 2 EraseBytes-CopyPart-
#5836078	REDUCE cov: 44 ft: 64 corp: 23/408b lim: 4096 exec/s: 2918039 rss: 42Mb L: 45/83 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#7184686	REDUCE cov: 44 ft: 64 corp: 23/407b lim: 4096 exec/s: 2394895 rss: 42Mb L: 82/82 MS: 2 EraseBytes-CopyPart-
#7418007	REDUCE cov: 44 ft: 64 corp: 23/406b lim: 4096 exec/s: 2472669 rss: 42Mb L: 81/81 MS: 1 EraseBytes-
#8388608	pulse  cov: 44 ft: 64 corp: 23/406b lim: 4096 exec/s: 2796202 rss: 42Mb
#13489540	REDUCE cov: 44 ft: 64 corp: 23/405b lim: 4096 exec/s: 2248256 rss: 42Mb L: 80/80 MS: 3 EraseBytes-ChangeBit-CopyPart-
#14713673	REDUCE cov: 44 ft: 64 corp: 23/404b lim: 4096 exec/s: 2452278 rss: 42Mb L: 79/79 MS: 3 CopyPart-ChangeBit-EraseBytes-
#15512920	REDUCE cov: 44 ft: 64 corp: 23/403b lim: 4096 exec/s: 2585486 rss: 42Mb L: 78/78 MS: 2 EraseBytes-CopyPart-
#15628956	REDUCE cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 2232708 rss: 42Mb L: 77/77 MS: 1 EraseBytes-
#16777216	pulse  cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 2396745 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 2396745 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 2314098 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 2314098 rss: 42Mb
#268435456	pulse  cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 2334221 rss: 42Mb
#281989611	DONE   cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 2330492 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\001" # Uses: 6213815
"\376\377\377\377\377\377\377\377" # Uses: 6209582
"\001\000\000\000" # Uses: 6385093
"\001\000" # Uses: 6456115
###### End of recommended dictionary. ######
Done 281989611 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.IL4iqU6WRj corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.iFtoNsnOyi corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#43505020	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 422378 rss: 43Mb L: 36/2785 MS: 1 EraseBytes-
#43903874	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 422152 rss: 43Mb L: 103/2785 MS: 4 CopyPart-EraseBytes-InsertRepeatedBytes-EraseBytes-
#44623052	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 420972 rss: 43Mb L: 113/2785 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#45260012	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 419074 rss: 43Mb L: 112/2785 MS: 5 ChangeBit-ChangeBit-CopyPart-EraseBytes-CopyPart-
#46023144	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 418392 rss: 43Mb L: 2743/2785 MS: 2 ChangeByte-EraseBytes-
#46637190	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 420154 rss: 43Mb L: 2781/2781 MS: 1 EraseBytes-
#47812452	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 419407 rss: 43Mb L: 111/2781 MS: 2 EraseBytes-PersAutoDict- DE: "\000\000\000\001"-
#47962333	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 420722 rss: 43Mb L: 108/2781 MS: 1 EraseBytes-
#48749815	REDUCE cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 420257 rss: 43Mb L: 154/2781 MS: 2 EraseBytes-ChangeBinInt-
#50542855	DONE   cov: 247 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 417709 rss: 43Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 77082
"\001\000\000\000" # Uses: 77710
"\000\000" # Uses: 77095
"\001\000\000\000\000\000\000\000" # Uses: 77595
"\377\377" # Uses: 77342
"\377\377\377\377\377\377\377\007" # Uses: 77370
"\003www\006googl\001\000\000\000m\000\000\001\000\001" # Uses: 76467
"\001\000" # Uses: 77381
"\004\000\000\000\000\000\000\000" # Uses: 77315
"\376\377\377\377" # Uses: 77621
"\003www\006go\177gle\003com\000\000\001\000\001" # Uses: 76657
"\003www\006google\003com\000\000\001\000\001" # Uses: 77038
"\001\000\000H" # Uses: 77235
"&\000\000\000\000\000\000\000" # Uses: 77724
"\001\000\000\000\000\000\000\014" # Uses: 76951
"\377\377\377\377\377\377\377\377" # Uses: 76959
".\000\000\000\000\000\000\000" # Uses: 77309
"\000\000\000\000\000\000\000\000" # Uses: 77508
"\000\000\000\000\000\000\000!" # Uses: 77439
"\376\377\377\323" # Uses: 77393
"\377\377\377\377\377\377\377\004" # Uses: 77054
"\323\377\377\377" # Uses: 76670
"\011\000\000\000" # Uses: 76984
"\377\377\377%" # Uses: 76991
"\235\377\377\377" # Uses: 76940
"\277\377\377\377" # Uses: 76734
"\004name\004test\000\000\034\000\001" # Uses: 77144
"\000\000\000\001" # Uses: 77079
"\000\000\000t" # Uses: 77318
"\003www\006go\246gle\003com\000\000\001\000\001" # Uses: 76579
"\373\000" # Uses: 76874
"\002\000\000\000\000\000\000\000" # Uses: 77107
"\004name\004tert\000\000\034\000\001" # Uses: 77176
"\022\000\000\000\000\000\000\000" # Uses: 76901
"\003\000\000\000\000\000\000\000" # Uses: 76761
"\000\011" # Uses: 76912
"\000S" # Uses: 76255
"\000\000\000\347" # Uses: 76113
"\377\377\377\022" # Uses: 76137
"\001\000\000\000\000\000\0006" # Uses: 74747
"\003www\006googl\227\003com\000\000\001\000\001" # Uses: 74553
"\000\000\000\000\000\000\000\307" # Uses: 74832
"\003www\001\206\006google\003com\000\000\001\000\001" # Uses: 73313
"\003www\006?oogle\003com\000\000\001\000\001" # Uses: 72805
"\377\377\377\377\377\377\377\000" # Uses: 72008
"U\000\000\000\000\000\000\000" # Uses: 70288
"\346\377\377\377" # Uses: 70421
"\001\000\000\001" # Uses: 69853
"\000\000\000\000" # Uses: 70026
"\377\377\377g" # Uses: 67893
"\377\377\377\237" # Uses: 66780
"\001\000\000\000\000\000\000\006" # Uses: 64868
"\003?\000\000\003www\006google\003com\000\000\001\000\001" # Uses: 62191
"&\000" # Uses: 61899
"\377\377\377\226" # Uses: 60042
"\377\377\377\336" # Uses: 59476
"@\377\377\377\377\377\377\377" # Uses: 56754
"\037\000\000\000\000\000\000\000" # Uses: 54503
"T\000\000\000\000\000\000\000" # Uses: 53100
"\001\000\000\000\000\000\000," # Uses: 53183
"\276\000" # Uses: 53561
" \000\000\000" # Uses: 52736
"\377\015" # Uses: 41072
"\000\000\000\000\000\000\000." # Uses: 34472
"\003\377\377\377" # Uses: 21512
"\003www\004n\337me\004test\000\000\034\000\001" # Uses: 20929
"\216\377\377\377" # Uses: 20238
###### End of recommended dictionary. ######
Done 50542855 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.iFtoNsnOyi corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.9J54e8THGE corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#2133393	REDUCE cov: 101 ft: 270 corp: 59/1263b lim: 4096 exec/s: 2133393 rss: 42Mb L: 89/132 MS: 1 EraseBytes-
#2227435	REDUCE cov: 101 ft: 270 corp: 59/1262b lim: 4096 exec/s: 2227435 rss: 42Mb L: 90/132 MS: 2 ChangeASCIIInt-EraseBytes-
#2436551	REDUCE cov: 101 ft: 270 corp: 59/1261b lim: 4096 exec/s: 2436551 rss: 42Mb L: 89/132 MS: 1 EraseBytes-
#2469597	REDUCE cov: 101 ft: 270 corp: 59/1258b lim: 4096 exec/s: 2469597 rss: 42Mb L: 86/132 MS: 1 EraseBytes-
#2479339	REDUCE cov: 101 ft: 270 corp: 59/1257b lim: 4096 exec/s: 2479339 rss: 42Mb L: 88/132 MS: 2 ChangeASCIIInt-EraseBytes-
#2512856	REDUCE cov: 101 ft: 270 corp: 59/1254b lim: 4096 exec/s: 2512856 rss: 42Mb L: 84/132 MS: 2 ChangeBinInt-EraseBytes-
#2566637	REDUCE cov: 101 ft: 270 corp: 59/1253b lim: 4096 exec/s: 2566637 rss: 42Mb L: 85/132 MS: 1 EraseBytes-
#2572069	REDUCE cov: 101 ft: 270 corp: 59/1252b lim: 4096 exec/s: 2572069 rss: 42Mb L: 21/132 MS: 2 ChangeBinInt-EraseBytes-
#2634423	REDUCE cov: 101 ft: 271 corp: 60/1380b lim: 4096 exec/s: 2634423 rss: 42Mb L: 128/132 MS: 4 CrossOver-ChangeByte-CrossOver-CopyPart-
#2646315	REDUCE cov: 101 ft: 271 corp: 60/1376b lim: 4096 exec/s: 2646315 rss: 42Mb L: 124/132 MS: 2 ChangeASCIIInt-EraseBytes-
#2659984	REDUCE cov: 101 ft: 271 corp: 60/1367b lim: 4096 exec/s: 2659984 rss: 42Mb L: 115/132 MS: 4 ChangeBinInt-ChangeByte-InsertByte-EraseBytes-
#2679745	REDUCE cov: 101 ft: 271 corp: 60/1349b lim: 4096 exec/s: 2679745 rss: 42Mb L: 97/132 MS: 1 EraseBytes-
#2788818	REDUCE cov: 101 ft: 271 corp: 60/1338b lim: 4096 exec/s: 2788818 rss: 42Mb L: 86/132 MS: 3 ChangeASCIIInt-InsertRepeatedBytes-EraseBytes-
#2829849	REDUCE cov: 101 ft: 271 corp: 60/1337b lim: 4096 exec/s: 2829849 rss: 42Mb L: 87/132 MS: 1 EraseBytes-
#3058727	REDUCE cov: 101 ft: 271 corp: 60/1336b lim: 4096 exec/s: 3058727 rss: 42Mb L: 84/132 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#3222298	REDUCE cov: 101 ft: 271 corp: 60/1335b lim: 4096 exec/s: 1611149 rss: 42Mb L: 20/132 MS: 1 EraseBytes-
#3597179	REDUCE cov: 101 ft: 271 corp: 60/1334b lim: 4096 exec/s: 1798589 rss: 42Mb L: 19/132 MS: 1 EraseBytes-
#4194304	pulse  cov: 101 ft: 271 corp: 60/1334b lim: 4096 exec/s: 2097152 rss: 42Mb
#4500350	REDUCE cov: 101 ft: 271 corp: 60/1332b lim: 4096 exec/s: 2250175 rss: 42Mb L: 84/132 MS: 1 EraseBytes-
#4501722	REDUCE cov: 101 ft: 271 corp: 60/1329b lim: 4096 exec/s: 2250861 rss: 42Mb L: 32/132 MS: 2 EraseBytes-ChangeBinInt-
#4502498	REDUCE cov: 101 ft: 288 corp: 61/1413b lim: 4096 exec/s: 2251249 rss: 42Mb L: 84/132 MS: 1 CopyPart-
#4682812	REDUCE cov: 101 ft: 288 corp: 61/1411b lim: 4096 exec/s: 2341406 rss: 42Mb L: 85/132 MS: 4 ChangeBinInt-EraseBytes-ChangeBit-CrossOver-
#5837923	REDUCE cov: 101 ft: 288 corp: 61/1410b lim: 4096 exec/s: 1945974 rss: 42Mb L: 18/132 MS: 1 EraseBytes-
#7803832	REDUCE cov: 101 ft: 288 corp: 61/1401b lim: 4096 exec/s: 1950958 rss: 42Mb L: 26/132 MS: 4 EraseBytes-CrossOver-ChangeBinInt-InsertByte-
#8001723	REDUCE cov: 101 ft: 288 corp: 61/1400b lim: 4096 exec/s: 1600344 rss: 42Mb L: 84/132 MS: 1 EraseBytes-
#8388608	pulse  cov: 101 ft: 288 corp: 61/1400b lim: 4096 exec/s: 1677721 rss: 42Mb
#11227239	NEW    cov: 101 ft: 290 corp: 62/1484b lim: 4096 exec/s: 1603891 rss: 42Mb L: 84/132 MS: 1 CopyPart-
#11311576	REDUCE cov: 101 ft: 290 corp: 62/1473b lim: 4096 exec/s: 1615939 rss: 42Mb L: 21/132 MS: 2 EraseBytes-CrossOver-
#12131418	REDUCE cov: 101 ft: 290 corp: 62/1468b lim: 4096 exec/s: 1733059 rss: 42Mb L: 16/132 MS: 2 EraseBytes-ChangeByte-
#13662736	REDUCE cov: 101 ft: 290 corp: 62/1460b lim: 4096 exec/s: 1707842 rss: 42Mb L: 8/132 MS: 3 ChangeBinInt-EraseBytes-EraseBytes-
#14264954	REDUCE cov: 101 ft: 290 corp: 62/1456b lim: 4096 exec/s: 1584994 rss: 42Mb L: 4/132 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#15965972	REDUCE cov: 101 ft: 290 corp: 62/1446b lim: 4096 exec/s: 1596597 rss: 42Mb L: 11/132 MS: 3 PersAutoDict-ChangeBit-EraseBytes- DE: "~\377\377\377\377\377\377\370"-
#16777216	pulse  cov: 101 ft: 290 corp: 62/1446b lim: 4096 exec/s: 1677721 rss: 42Mb
#17910749	REDUCE cov: 101 ft: 290 corp: 62/1445b lim: 4096 exec/s: 1628249 rss: 42Mb L: 5/132 MS: 2 CrossOver-EraseBytes-
#19324073	REDUCE cov: 101 ft: 290 corp: 62/1443b lim: 4096 exec/s: 1610339 rss: 42Mb L: 4/132 MS: 4 ChangeBinInt-EraseBytes-EraseBytes-CrossOver-
#19952636	REDUCE cov: 101 ft: 290 corp: 62/1438b lim: 4096 exec/s: 1662719 rss: 42Mb L: 17/132 MS: 3 EraseBytes-ChangeBit-ChangeBinInt-
#20232852	REDUCE cov: 101 ft: 290 corp: 62/1437b lim: 4096 exec/s: 1686071 rss: 42Mb L: 4/132 MS: 1 EraseBytes-
#21100786	REDUCE cov: 101 ft: 290 corp: 62/1434b lim: 4096 exec/s: 1623137 rss: 42Mb L: 23/132 MS: 4 ChangeBinInt-ChangeBinInt-ChangeByte-EraseBytes-
#30886976	REDUCE cov: 101 ft: 290 corp: 62/1433b lim: 4096 exec/s: 1625630 rss: 42Mb L: 5/132 MS: 5 ChangeByte-InsertByte-CopyPart-EraseBytes-ChangeBinInt-
#33554432	pulse  cov: 101 ft: 290 corp: 62/1433b lim: 4096 exec/s: 1597830 rss: 42Mb
#37500218	REDUCE cov: 101 ft: 290 corp: 62/1429b lim: 4096 exec/s: 1630444 rss: 42Mb L: 13/132 MS: 2 EraseBytes-ChangeBit-
#42554115	REDUCE cov: 101 ft: 290 corp: 62/1426b lim: 4096 exec/s: 1636696 rss: 42Mb L: 32/132 MS: 2 ChangeBinInt-EraseBytes-
#46705092	REDUCE cov: 101 ft: 290 corp: 62/1422b lim: 4096 exec/s: 1610520 rss: 42Mb L: 37/132 MS: 2 ChangeBit-EraseBytes-
#50168920	REDUCE cov: 101 ft: 290 corp: 62/1417b lim: 4096 exec/s: 1618352 rss: 42Mb L: 10/132 MS: 3 ShuffleBytes-CrossOver-EraseBytes-
#50794008	REDUCE cov: 101 ft: 290 corp: 62/1416b lim: 4096 exec/s: 1638516 rss: 42Mb L: 9/132 MS: 3 EraseBytes-ChangeBit-CrossOver-
#55447196	REDUCE cov: 101 ft: 290 corp: 62/1415b lim: 4096 exec/s: 1630799 rss: 42Mb L: 22/132 MS: 2 EraseBytes-CrossOver-
#60225834	REDUCE cov: 101 ft: 290 corp: 62/1414b lim: 4096 exec/s: 1627725 rss: 42Mb L: 83/132 MS: 2 ChangeBit-EraseBytes-
#64092151	REDUCE cov: 101 ft: 290 corp: 62/1413b lim: 4096 exec/s: 1602303 rss: 42Mb L: 82/132 MS: 2 ChangeASCIIInt-EraseBytes-
#64382064	REDUCE cov: 101 ft: 290 corp: 62/1412b lim: 4096 exec/s: 1609551 rss: 42Mb L: 12/132 MS: 3 ChangeBit-EraseBytes-CrossOver-
#65562268	REDUCE cov: 101 ft: 290 corp: 62/1410b lim: 4096 exec/s: 1599079 rss: 42Mb L: 9/132 MS: 4 ShuffleBytes-ChangeBinInt-CrossOver-EraseBytes-
#65594266	REDUCE cov: 101 ft: 290 corp: 62/1409b lim: 4096 exec/s: 1599860 rss: 42Mb L: 8/132 MS: 3 ChangeASCIIInt-ChangeByte-EraseBytes-
#65600385	REDUCE cov: 101 ft: 290 corp: 62/1408b lim: 4096 exec/s: 1600009 rss: 42Mb L: 7/132 MS: 4 CopyPart-PersAutoDict-ShuffleBytes-EraseBytes- DE: "\005\000\000\000"-
#65696400	REDUCE cov: 101 ft: 290 corp: 62/1407b lim: 4096 exec/s: 1602351 rss: 42Mb L: 6/132 MS: 5 CopyPart-InsertByte-EraseBytes-InsertByte-EraseBytes-
#65858806	REDUCE cov: 101 ft: 290 corp: 62/1406b lim: 4096 exec/s: 1606312 rss: 42Mb L: 5/132 MS: 1 EraseBytes-
#67108864	pulse  cov: 101 ft: 290 corp: 62/1406b lim: 4096 exec/s: 1597830 rss: 42Mb
#71162063	REDUCE cov: 101 ft: 290 corp: 62/1394b lim: 4096 exec/s: 1617319 rss: 42Mb L: 10/132 MS: 3 EraseBytes-EraseBytes-EraseBytes-
#75488097	REDUCE cov: 101 ft: 290 corp: 62/1389b lim: 4096 exec/s: 1606129 rss: 42Mb L: 6/132 MS: 5 ChangeByte-ChangeBinInt-ShuffleBytes-CrossOver-EraseBytes-
#77981470	REDUCE cov: 101 ft: 290 corp: 62/1388b lim: 4096 exec/s: 1624613 rss: 42Mb L: 14/132 MS: 3 EraseBytes-ChangeBit-CrossOver-
#81539062	REDUCE cov: 101 ft: 290 corp: 62/1372b lim: 4096 exec/s: 1598805 rss: 42Mb L: 16/132 MS: 2 EraseBytes-ChangeBit-
#84717265	REDUCE cov: 101 ft: 290 corp: 62/1368b lim: 4096 exec/s: 1598438 rss: 42Mb L: 6/132 MS: 3 ChangeBit-EraseBytes-ChangeBinInt-
#88386097	REDUCE cov: 101 ft: 290 corp: 62/1364b lim: 4096 exec/s: 1607019 rss: 42Mb L: 12/132 MS: 2 EraseBytes-ChangeBit-
#104793299	REDUCE cov: 101 ft: 290 corp: 62/1360b lim: 4096 exec/s: 1612204 rss: 42Mb L: 8/132 MS: 2 CrossOver-EraseBytes-
#105113072	REDUCE cov: 101 ft: 290 corp: 62/1358b lim: 4096 exec/s: 1617124 rss: 42Mb L: 39/132 MS: 3 CrossOver-ChangeByte-EraseBytes-
#112131459	NEW    cov: 101 ft: 294 corp: 63/1393b lim: 4096 exec/s: 1625093 rss: 42Mb L: 35/132 MS: 2 CrossOver-CrossOver-
#134217728	pulse  cov: 101 ft: 294 corp: 63/1393b lim: 4096 exec/s: 1617081 rss: 42Mb
#147372356	REDUCE cov: 101 ft: 294 corp: 63/1392b lim: 4096 exec/s: 1637470 rss: 42Mb L: 5/132 MS: 2 ChangeBinInt-EraseBytes-
#174587563	REDUCE cov: 101 ft: 294 corp: 63/1391b lim: 4096 exec/s: 1631659 rss: 42Mb L: 44/132 MS: 2 EraseBytes-ChangeBinInt-
#191660805	REDUCE cov: 101 ft: 294 corp: 63/1385b lim: 4096 exec/s: 1638126 rss: 42Mb L: 29/132 MS: 2 EraseBytes-ChangeByte-
#196747895	DONE   cov: 101 ft: 294 corp: 63/1385b lim: 4096 exec/s: 1626015 rss: 42Mb
###### Recommended dictionary. ######
"\001\000" # Uses: 2327588
"\001\000\000\000\000\000\000\001" # Uses: 2225074
"\377\377\377\377\377\377\377\377" # Uses: 2225395
"\377\377\377\022" # Uses: 2309271
"\005\000\000\000" # Uses: 2309867
"~\377\377\377\377\377\377\370" # Uses: 2224511
"\377\377\377\377" # Uses: 2312255
"\000\000\000\000\000\000\000\003" # Uses: 2200807
###### End of recommended dictionary. ######
Done 196747895 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.9J54e8THGE corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.e0Lr5L4jVT corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\3771" # Uses: 1170
"\000\000\000\000\000\000\000\012" # Uses: 1149
"\001\000\000\000" # Uses: 1122
"\305\000\000\000\000\000\000\000" # Uses: 1146
"'\000\000\000" # Uses: 1110
"\003\000\000\000\000\000\000\000" # Uses: 1089
"\037\000" # Uses: 1112
"\000\000@\377" # Uses: 1146
"\004\000\000\000\000\000\000\000" # Uses: 1100
"\251\252\252\252\252\252\252\002" # Uses: 1057
"\377\374\007\370" # Uses: 1101
"VUUUUUU\005" # Uses: 1031
"\377\377\000\000" # Uses: 1078
"\013\000\000\000" # Uses: 1034
"\345\000\000\000\000\000\000\000" # Uses: 1046
"U\000\000\000\000\000\000\000" # Uses: 1045
"\375\000\000\000" # Uses: 1036
"\000\301\000\000" # Uses: 983
"\377\007" # Uses: 1022
"\002\000\000\000\000\000\000\200" # Uses: 1025
"\001\002" # Uses: 975
"/\000\000\000" # Uses: 952
"\234\000" # Uses: 983
"\011\000" # Uses: 943
"\377\377\377\377\377\377\004@" # Uses: 1011
"\377\377\354\354" # Uses: 971
"\377\377\377\377\377\377\377\017" # Uses: 917
"\210\004\000\000\000\000\000\000" # Uses: 904
"\377\377\377\204" # Uses: 903
"\377\377\377\377\377\377\377\014" # Uses: 953
"\377\377\377\014" # Uses: 890
"\377\377\377Q" # Uses: 930
"\001\000\000\000\000\000\005{" # Uses: 914
"\005\000\000\000\000\000\000\000" # Uses: 868
"\236\000\000\000\000\000\000\000" # Uses: 878
";\000\000\000\000\000\000\000" # Uses: 883
"\200\000\000\000\000\000\000\001" # Uses: 797
"\001\000" # Uses: 857
"\026\000" # Uses: 859
"\000\004" # Uses: 773
"\000\000\000\000\000\000\000\014" # Uses: 792
"\377\012" # Uses: 878
"\361\207Z\023\000\000\000\000" # Uses: 814
"\201\000\000\000\000\000\000\003" # Uses: 762
"Q\000" # Uses: 818
"\377R" # Uses: 847
"2\000\000\000\000\000\000\000" # Uses: 803
"\340\000\000\000\000\000\000\000" # Uses: 715
"\001\000\000\000\000\000\006\000" # Uses: 816
"\000\026" # Uses: 752
"\001\017" # Uses: 735
"\001^" # Uses: 761
"\001\011" # Uses: 710
"\023\000" # Uses: 685
"\251\252\252\252\252\252\252\012" # Uses: 670
"\000\000\000\000\000\000\000v" # Uses: 630
"\000\000\000\000\000\000\000=" # Uses: 536
"\377\377\377\377\377\377\377\016" # Uses: 546
"\377\000" # Uses: 499
"\020\000\000\000\000\000\000\000" # Uses: 498
"\377\030" # Uses: 454
"\025\000\000\000" # Uses: 417
"\007\000\000\000\000\000\000\000" # Uses: 430
"\001\000\000\000\000\000\002\323" # Uses: 403
"\010\000\000\000" # Uses: 324
"\001\000\000\000\000\000\000\020" # Uses: 339
"\020\000" # Uses: 339
"5\000\000\000" # Uses: 335
"\000\015" # Uses: 254
"\000\000\000\000\000\000\000\272" # Uses: 249
"\000\000\000\000\000\000\000\003" # Uses: 227
"\377\377\377\377\377\377\000\214" # Uses: 238
"\000\000\000\000\000\000\000\001" # Uses: 204
"\000\000\000)" # Uses: 133
"\271\000\000\000" # Uses: 116
"\000\000\000\376" # Uses: 41
"\000\377\003\375" # Uses: 32
"\373\000E\377" # Uses: 40
###### End of recommended dictionary. ######
Done 2479171 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.e0Lr5L4jVT corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.RCPkkYEXOe corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000" # Uses: 322
"\000\000\000\000\000\000\003\000" # Uses: 321
"\376\307\376\013" # Uses: 317
"\022\000\000\000\000\000\000\000" # Uses: 374
"VUUUUUU\005" # Uses: 304
"\200\000\000\000\015\000\000\000\000\000\001\000\000\000\000\000" # Uses: 359
"\001\000" # Uses: 330
"U\000\000\000" # Uses: 325
"\022\022\022\022\022\022\022\022\022\022\022\022\022\022\022J\022\022" # Uses: 312
"\000\000\000\000\000\000\001R" # Uses: 294
"\000\000\000\000\000\000\000\005" # Uses: 299
"\200\001\000\000\000\000\000\000" # Uses: 303
"\000\000\000\221\200\000\000\000\015\000\000>\000\000\000\000" # Uses: 271
"\377\377\377\377\377\377\377\026" # Uses: 254
"\016\000\000\000\000\000\000\000" # Uses: 286
"\000\000\000\374" # Uses: 283
"\377\377\377\377\377\377\377l" # Uses: 267
"\007\000" # Uses: 292
"\251\252\252\252\252\252\252\002" # Uses: 248
"\377\377\377E" # Uses: 290
"\000\000\000\000\000\000\000M" # Uses: 289
"*\000\000\000\000\000\000\000" # Uses: 281
"\001\000\000\202" # Uses: 285
"\001\000\000\000\000\000\000\004" # Uses: 292
"\022\022\022\022\022\022\022\022\022\022\022\022\022\360\022\022\022\022" # Uses: 235
"\000\000\000\000\000\000\000\013" # Uses: 255
"\000\000\000\001\000\000\000\000\000\000\000\000\222\000\000\000\000\000\000\000\000\000\000\000" # Uses: 241
"\201\000\000\000" # Uses: 246
"\000\377\000\000c-fetch-mode\010navigate\377" # Uses: 239
"\022\022\022\022\022\022\022\022\0222\022\022\022\022\022\022\022\022" # Uses: 242
"\377\377\377\377\377\377\377\016" # Uses: 270
"D\000\000\000" # Uses: 218
"@\000\000\000\000\000\000\000" # Uses: 210
"\252\252\252\252\252\252\252\002" # Uses: 210
"~\377\377\377\377\377\377\361" # Uses: 217
"K\000" # Uses: 222
"\021\001\000\000\000\000\000\000" # Uses: 215
"\000\000\000\000\000\000\000\012" # Uses: 203
"p\000\000\000\000\000\000\000" # Uses: 196
"\005\000\000\000\000\000\000\000" # Uses: 194
"\006\006\006\006\377\377" # Uses: 184
"\007\007\007,\007\007\007" # Uses: 194
"\001\000\000D" # Uses: 203
"\000T" # Uses: 181
"\377\377\377>" # Uses: 165
"\0019" # Uses: 156
"\000\000\000\221\200\000\000\000\015\004\000>\000\000\000\000" # Uses: 165
"\001\000\000\000\000\000\000\010" # Uses: 167
"\001\000\000\000\000\000\000\007" # Uses: 181
"\001\017" # Uses: 135
"\007\007\377\007\007\007\007" # Uses: 150
"\001\000\000\000\000\000\000\001" # Uses: 147
"2\000\000\000\000\000\000\000" # Uses: 147
"\007\007\007\007?\007\007" # Uses: 139
"ET\000\377\377\000\000" # Uses: 107
"\017\017\017\017\007\007\007\007\007\377\000\025ET\000" # Uses: 123
"\360\022" # Uses: 105
"\000\377\000\000\000\000\000\000 \200\000\000\000\015\000\000\000\000\000\000\000\000\000\000\000\000" # Uses: 96
"k\000\000\000\000\000\000\000" # Uses: 100
"\377\377\377\016" # Uses: 87
"\022\022\022\022\022\022\022\022\022\022\022\022\022\022\000\000\001!" # Uses: 88
"\001\260\377\377" # Uses: 83
"}\000\000\000\000\000\000\000" # Uses: 66
"\007\007\007\007\007>\007" # Uses: 78
"\007\007\007\007\007\000\000" # Uses: 61
"\273\350\242\213.\272\350\002" # Uses: 87
"\377b" # Uses: 42
"\001\000\000\000\000\000\000\006" # Uses: 44
"\006\000\000\000\000\000\000\000" # Uses: 45
"C\000\000\000\000\000\000\000" # Uses: 35
"2\022\022\022\022\022\022\022\022\022\022\022\022\022\022\022\022\022" # Uses: 28
"\377\377\377I" # Uses: 34
"\000\000\000\035" # Uses: 44
"?\000" # Uses: 21
"!!!!!!!!!\014\014\014\014\014\014\014\014" # Uses: 20
"\000\024" # Uses: 18
"\014\000" # Uses: 21
"\000\001\000\000\000\000\000\000" # Uses: 17
###### End of recommended dictionary. ######
Done 1769226 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.RCPkkYEXOe corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.zLQWrHsN20 corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\000\263" # Uses: 1136
"\000\000\000\000\000\000\000\026" # Uses: 1064
"\017\000\000\000" # Uses: 1125
"\030V" # Uses: 1073
"=\001\000\000\000\000\000\000" # Uses: 1086
"\002\000\000\000\000\000\000\000" # Uses: 1105
"\377\377\377\377\377\377\000\030" # Uses: 1028
"\011\000\000\000\000\000\000\000" # Uses: 1088
"\243\377\005\000" # Uses: 1087
"\371\377u\000" # Uses: 1084
"\004\000\000\000" # Uses: 978
"\205\004\000\000\000\000\000\000" # Uses: 1000
"%\3778\000" # Uses: 967
"\033\000\000\000\000\000\000\000" # Uses: 995
"\000\001\001\277" # Uses: 996
"\001\000\000\000\000\000\000\003" # Uses: 1007
"\373\017\003\000" # Uses: 1020
"\001\000\000\000\000\000\002v" # Uses: 944
"\000\000\000\000\000\000\000\002" # Uses: 994
"\000\000\000\000\000\000\000m" # Uses: 992
"\360\377\251\000" # Uses: 934
"\336\021\022\000" # Uses: 863
"\321\000\000\000\000\000\000\000" # Uses: 883
"\266\000\000\000\000\000\000\000" # Uses: 846
"\010\004\000\000\000\000\000\000" # Uses: 839
"\001\000" # Uses: 886
"\336gb\000" # Uses: 837
"\377\364\365F" # Uses: 752
"\273\001\000\000\000\000\000\000" # Uses: 793
"\007\000" # Uses: 779
"\212\002\000\000\000\000\000\000" # Uses: 756
"\377\377\377\377\377\377\377\011" # Uses: 732
"\001\000\000\001" # Uses: 737
"\000\222\"\244" # Uses: 767
"p\203" # Uses: 732
"\006*" # Uses: 778
"f\000\000\000\000\000\000\000" # Uses: 700
"\3773" # Uses: 716
"\246l\177\000" # Uses: 648
"\022\003\000\000\000\000\000\000" # Uses: 687
"\377\377\377\377\377\377\377\033" # Uses: 634
"\377x\000w" # Uses: 697
"%\335\000\000" # Uses: 656
"\001\011" # Uses: 699
"\000\377\377\034" # Uses: 699
"\362\003\000\000\000\000\000\000" # Uses: 641
"\377\377\377\377\377\377\377\017" # Uses: 611
"\361\000\000\000\000\000\000\000" # Uses: 598
"&\000\000\000\000\000\000\000" # Uses: 605
"\350\000\000\000\000\000\000\000" # Uses: 588
"g\000\000\000" # Uses: 552
"\007\000\000\000" # Uses: 571
"\252\377\003\000" # Uses: 540
"\360\000\000\000\000\000\000\000" # Uses: 543
"_\237\000\000" # Uses: 507
"1\321" # Uses: 481
"\001\000\000\000\000\000\000*" # Uses: 471
"\000\377\376D" # Uses: 451
"\263\011" # Uses: 446
"\201\000\000\000\000\000\000\000" # Uses: 428
"\000\000\000\000\000\000\002K" # Uses: 407
"\001\000\000\000\000\000\000@" # Uses: 433
"\356\377\377\000" # Uses: 398
"\377\377\377\377\377\377\377u" # Uses: 371
"\000\000\000\005" # Uses: 308
"\001\000\000\000\000\000\000\004" # Uses: 341
"\010\000" # Uses: 328
"\315\000\000\000\000\000\000\000" # Uses: 244
"z\000\000\000\000\000\000\000" # Uses: 230
"\001\000\004|" # Uses: 217
"M\000\000\000\000\000\000\000" # Uses: 175
"\006UUUUUUU" # Uses: 142
"\377\377\377\377\377\377\377+" # Uses: 138
"c\363\243\000" # Uses: 87
"Q\364" # Uses: 71
"\010Y" # Uses: 89
"u\376w\000" # Uses: 53
"\000:\377\375" # Uses: 17
###### End of recommended dictionary. ######
Done 2233592 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.zLQWrHsN20 corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.K2UQX2ZCEG corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\264\000\000\000\000\000\000\000" # Uses: 969
"K\001\000\000\000\000\000\000" # Uses: 949
"UnknownFramePayload 7" # Uses: 894
"%\000\000\000" # Uses: 893
"\000\000-\025" # Uses: 897
"\377\377\377\201" # Uses: 934
"\000\000\000\000\000\000\001\030" # Uses: 900
"204" # Uses: 881
"\276\003\000\000" # Uses: 876
"\377\377\377\377\377\377\377i" # Uses: 851
"\001\000\003Y" # Uses: 866
"\037\001\000\000\000\000\000\000" # Uses: 949
"VUUUUUU\005" # Uses: 889
"\000\027" # Uses: 818
"\001\000\000\007" # Uses: 869
"\001K" # Uses: 864
"\001\002" # Uses: 847
"\024\373" # Uses: 833
"\233\000\000\000" # Uses: 817
"\377c" # Uses: 803
"\000\000\000\006" # Uses: 837
"\022\000" # Uses: 768
"\377\026" # Uses: 796
"\012\001" # Uses: 700
"T\000\000\000\000\000\000\000" # Uses: 761
"TUUUUUU\005" # Uses: 772
"\001\273" # Uses: 771
"\001\000\000\020" # Uses: 772
"dY \000" # Uses: 742
"\025\000\000\000" # Uses: 758
"\377\377\377\377\377\377\377z" # Uses: 749
"\000\000\000\000\000\000\000\022" # Uses: 750
"\373\010\000\000" # Uses: 737
"\014\000" # Uses: 659
"\377\262" # Uses: 665
"Y\000" # Uses: 664
"\000\000\000\000\000\000\000=" # Uses: 646
"A\000\000\000\000\000\000\000" # Uses: 650
"\031\000\000\000\000\000\000\000" # Uses: 631
"\001\000\000\000\000\000\000\011" # Uses: 635
"M\000\000\000\000\000\000\000" # Uses: 600
"\000\000\000\000\000\000\000\315" # Uses: 628
"\377\001" # Uses: 606
"\031\001\000\000\000\000\000\000" # Uses: 602
"\001\274" # Uses: 619
"\337\000" # Uses: 613
"\003\222I$\222I$\222" # Uses: 514
"\020\002\000\000" # Uses: 592
"\001\000\000\026" # Uses: 598
"L\000" # Uses: 594
"\205\001\000\000\000\000\000\000" # Uses: 575
"G\000\000\000\000\000\000\000" # Uses: 539
"\011\000\000\000\000\000\000\000" # Uses: 537
"\000\025" # Uses: 568
"\001\000\000\022" # Uses: 546
"\306\000\000\000\000\000\000\000" # Uses: 514
"\001\000\000\000\000\000\000`" # Uses: 514
"\036\000\000\000\000\000\000\000" # Uses: 510
"\000\000\000\000\000\000\000\012" # Uses: 511
"K\003\000\000\000\000\000\000" # Uses: 453
"\000\000\000\000\000\000\003\251" # Uses: 463
"\377\377\377\377\377\377\377\014" # Uses: 482
"~\000\000\000" # Uses: 469
"\000b" # Uses: 410
"\377\000\000\000" # Uses: 411
"8\367v\236\360)\000\000" # Uses: 340
"\377\377\377\377\377\377\005Z" # Uses: 334
"\004z" # Uses: 323
"\001\000\000\000\000\000\000\012" # Uses: 302
"l\000\000\000" # Uses: 321
"\377\377\377\034" # Uses: 294
"\272\000\000\000" # Uses: 270
"\021\000\000\000\000\000\000\000" # Uses: 165
"\265\003" # Uses: 139
"\377\377\377\377\377\377\377G" # Uses: 142
"\001\000\000\000\000\000\000\015" # Uses: 140
"UnknownFramePayload 9" # Uses: 106
"\377\377\377\002" # Uses: 6
###### End of recommended dictionary. ######
Done 5559425 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.K2UQX2ZCEG corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.0xEcdW0xcu corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#19441692	REDUCE cov: 134 ft: 578 corp: 148/14687b lim: 4096 exec/s: 194416 rss: 43Mb L: 940/1689 MS: 2 ChangeByte-EraseBytes-
#19752258	REDUCE cov: 134 ft: 578 corp: 148/14686b lim: 4096 exec/s: 195566 rss: 43Mb L: 77/1689 MS: 1 EraseBytes-
#20065589	REDUCE cov: 134 ft: 578 corp: 148/14685b lim: 4096 exec/s: 194811 rss: 43Mb L: 329/1689 MS: 1 EraseBytes-
#20776736	REDUCE cov: 134 ft: 578 corp: 148/14657b lim: 4096 exec/s: 194175 rss: 43Mb L: 912/1689 MS: 2 ChangeASCIIInt-EraseBytes-
#20879953	REDUCE cov: 134 ft: 578 corp: 148/14656b lim: 4096 exec/s: 195139 rss: 43Mb L: 122/1689 MS: 2 ChangeBinInt-EraseBytes-
#20986520	REDUCE cov: 134 ft: 578 corp: 148/14655b lim: 4096 exec/s: 194319 rss: 43Mb L: 265/1689 MS: 2 ChangeByte-EraseBytes-
#21200016	REDUCE cov: 134 ft: 578 corp: 148/14654b lim: 4096 exec/s: 194495 rss: 43Mb L: 121/1689 MS: 1 EraseBytes-
#21256259	REDUCE cov: 134 ft: 578 corp: 148/14634b lim: 4096 exec/s: 195011 rss: 43Mb L: 1669/1669 MS: 3 ChangeBit-EraseBytes-CopyPart-
#21450196	REDUCE cov: 134 ft: 578 corp: 148/14633b lim: 4096 exec/s: 195001 rss: 43Mb L: 328/1669 MS: 2 ChangeBit-EraseBytes-
#21758578	REDUCE cov: 134 ft: 578 corp: 148/14628b lim: 4096 exec/s: 196023 rss: 43Mb L: 808/1669 MS: 2 EraseBytes-CopyPart-
#21809210	REDUCE cov: 134 ft: 578 corp: 148/14626b lim: 4096 exec/s: 194725 rss: 43Mb L: 41/1669 MS: 2 ChangeASCIIInt-EraseBytes-
#21853589	REDUCE cov: 134 ft: 578 corp: 148/14604b lim: 4096 exec/s: 195121 rss: 43Mb L: 702/1669 MS: 4 CopyPart-ChangeASCIIInt-EraseBytes-EraseBytes-
#21981730	REDUCE cov: 134 ft: 578 corp: 148/14603b lim: 4096 exec/s: 194528 rss: 43Mb L: 171/1669 MS: 1 EraseBytes-
#22318002	REDUCE cov: 134 ft: 578 corp: 148/14601b lim: 4096 exec/s: 195771 rss: 43Mb L: 12/1669 MS: 2 CrossOver-EraseBytes-
#22455508	REDUCE cov: 134 ft: 578 corp: 148/14600b lim: 4096 exec/s: 195265 rss: 43Mb L: 262/1669 MS: 1 EraseBytes-
#22458600	REDUCE cov: 134 ft: 578 corp: 148/14598b lim: 4096 exec/s: 195292 rss: 43Mb L: 295/1669 MS: 2 ChangeBinInt-EraseBytes-
#22641328	REDUCE cov: 134 ft: 578 corp: 148/14586b lim: 4096 exec/s: 195183 rss: 43Mb L: 316/1669 MS: 3 InsertByte-ChangeBinInt-EraseBytes-
#22773102	REDUCE cov: 134 ft: 578 corp: 148/14585b lim: 4096 exec/s: 194641 rss: 43Mb L: 11/1669 MS: 4 CopyPart-ChangeBit-ChangeBinInt-EraseBytes-
#22966124	REDUCE cov: 134 ft: 578 corp: 148/14584b lim: 4096 exec/s: 194628 rss: 43Mb L: 11/1669 MS: 2 ChangeASCIIInt-EraseBytes-
#23079265	REDUCE cov: 134 ft: 578 corp: 148/14574b lim: 4096 exec/s: 195586 rss: 43Mb L: 803/1669 MS: 1 EraseBytes-
#23080686	REDUCE cov: 134 ft: 578 corp: 148/14572b lim: 4096 exec/s: 195599 rss: 43Mb L: 169/1669 MS: 1 EraseBytes-
#23145978	REDUCE cov: 134 ft: 578 corp: 148/14571b lim: 4096 exec/s: 196152 rss: 43Mb L: 19/1669 MS: 2 EraseBytes-ChangeBinInt-
#23153069	REDUCE cov: 134 ft: 578 corp: 148/14570b lim: 4096 exec/s: 194563 rss: 43Mb L: 55/1669 MS: 1 EraseBytes-
#23248601	REDUCE cov: 134 ft: 578 corp: 148/14568b lim: 4096 exec/s: 195366 rss: 43Mb L: 17/1669 MS: 2 EraseBytes-CopyPart-
#23314362	REDUCE cov: 134 ft: 578 corp: 148/14567b lim: 4096 exec/s: 195919 rss: 43Mb L: 807/1669 MS: 1 EraseBytes-
#23324072	REDUCE cov: 134 ft: 578 corp: 148/14566b lim: 4096 exec/s: 196000 rss: 43Mb L: 10/1669 MS: 5 ShuffleBytes-CopyPart-EraseBytes-InsertByte-CrossOver-
#23324418	REDUCE cov: 134 ft: 578 corp: 148/14565b lim: 4096 exec/s: 196003 rss: 43Mb L: 701/1669 MS: 1 EraseBytes-
#23537176	REDUCE cov: 134 ft: 578 corp: 148/14547b lim: 4096 exec/s: 196143 rss: 43Mb L: 605/1669 MS: 3 PersAutoDict-EraseBytes-CopyPart- DE: ";\000"-
#23537241	DONE   cov: 134 ft: 578 corp: 148/14547b lim: 4096 exec/s: 194522 rss: 43Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 50393
"\034\000\000\000\000\000\000\000" # Uses: 49229
"\000\000\000\000\000\000\000\000" # Uses: 48609
"\000\000\000\000" # Uses: 50448
"\377\377" # Uses: 50417
"\001\000" # Uses: 50449
"\377\013" # Uses: 50136
"\377\377\377\377\377\377\377\012" # Uses: 48546
"\001\000\000\000\000\000\000\004" # Uses: 49089
"\001\000\000\026" # Uses: 49906
"\377\377\377\377\377\377\377\027" # Uses: 48790
"\001\000\000\000\000\000W\275" # Uses: 48742
"\377\377\377\377" # Uses: 50127
"\377\027" # Uses: 50143
"[\000\000\000\000\000\000\000" # Uses: 48346
"\001\000\000\000" # Uses: 49286
"\001\000\000\000\000\000\000\010" # Uses: 48483
"\001\000\000\000\000\000\000\020" # Uses: 48257
"\001\000\000I" # Uses: 49497
"Y\000" # Uses: 50148
"\034\000\000\000" # Uses: 49614
"\001\000\000\000\000\000\000f" # Uses: 48062
"\004\000\000\000" # Uses: 49196
"\000\000\001\012" # Uses: 48763
"\377\377\377\377\377\377\000\376" # Uses: 48182
"\000\000\000\000\000\000\000\001" # Uses: 47610
"\000\021" # Uses: 48646
"\006\002\000\000\000\000\000\000" # Uses: 47194
"Z\000\000\000\000\000\000\000" # Uses: 46733
"\376\377\377\377\377\377\377\377" # Uses: 46880
"\001\000\000\000\000\000\000\001" # Uses: 46215
"\003\030" # Uses: 46798
"F\000" # Uses: 46746
";\000" # Uses: 46105
"\030\000\000\000" # Uses: 44512
"\376\377\376\277" # Uses: 42205
"\012\000\000\000\000\000\000\000" # Uses: 40183
"\000\017" # Uses: 40799
"\200\377\377\377\377\377\377\370" # Uses: 34195
"\001@\000\000\000\000\000\000" # Uses: 32999
"2\000\000\000" # Uses: 33621
"\377\377\377\377\377\377\000\000" # Uses: 31086
"\000\030" # Uses: 27881
"\014\000\000\000" # Uses: 26061
"2\000\000\000\000\000\000\000" # Uses: 23977
"\001\000\000\000\000\000\000\223" # Uses: 21359
"\001\022" # Uses: 19913
"-\000\000\000" # Uses: 17693
###### End of recommended dictionary. ######
Done 23537241 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.0xEcdW0xcu corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.0rRcZpDRgX corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"content-eecate" # Uses: 369
"\377\016" # Uses: 406
"tro~ten" # Uses: 341
"\001\000\000\025" # Uses: 363
"cxnte" # Uses: 397
"\011\000\000\000\000\000\000\000" # Uses: 368
"\367\377\377\377\377\377\377\177" # Uses: 340
"co~tent" # Uses: 363
"ct-not" # Uses: 332
"\377\020" # Uses: 345
"conoe" # Uses: 353
"content%lengt_" # Uses: 341
"~\377\377\377\377\377\377\370" # Uses: 321
"c\212ZL" # Uses: 334
"\000\000\000\000\000\000\000\012" # Uses: 337
"\371\377\377\377\377\377\377\177" # Uses: 288
"\002\000\000\000" # Uses: 317
"\001\000\000\006" # Uses: 301
"ct-no" # Uses: 306
"\230\001" # Uses: 320
"\034\000\000\000" # Uses: 322
"ct-noteneec" # Uses: 303
"cnntent" # Uses: 294
"\003\000\000\000\000\000\000\000" # Uses: 320
"proxy-auoxy-auth" # Uses: 300
"\000\000\000\000\000\000\000\035" # Uses: 294
"\377\377\377\377\377\377\377\021" # Uses: 272
"TUUUUUU\005" # Uses: 271
"xy-authentiate" # Uses: 302
"0!coectio" # Uses: 266
"conate" # Uses: 241
"\377\377\377\003" # Uses: 236
"\370\377\377\377" # Uses: 264
"content-e" # Uses: 219
"content-ee" # Uses: 216
"\001\034" # Uses: 199
"cat+e" # Uses: 219
"cet-cookie" # Uses: 224
"proxy-iute" # Uses: 247
"coc" # Uses: 207
"p666666666" # Uses: 206
"\001\227" # Uses: 220
"co~ten" # Uses: 204
"cte" # Uses: 185
"\001\000\000\002" # Uses: 182
"\377\377\377\007" # Uses: 166
"cot-a" # Uses: 147
"proxy" # Uses: 175
"\001r" # Uses: 136
"ngth" # Uses: 175
"icate" # Uses: 151
"\000\000\000\035" # Uses: 139
"coote" # Uses: 144
"kev-cookie" # Uses: 127
"co~tent-ate" # Uses: 130
"\242\000" # Uses: 100
"kt\357O" # Uses: 135
"\003\000" # Uses: 133
"\217\376\377\377" # Uses: 118
"pro" # Uses: 118
"co~" # Uses: 108
"ttic`a" # Uses: 122
"prkie" # Uses: 98
"henticae" # Uses: 95
"co%ten" # Uses: 105
"kol" # Uses: 100
"M\012\177W" # Uses: 71
"proxtion" # Uses: 66
"\200\377\377\377\377\377\377\377" # Uses: 85
"ct-noteneecate" # Uses: 62
"conten" # Uses: 48
"roxy-authenticate" # Uses: 32
"?\000\000\000\000\000\000\000" # Uses: 37
"\000\012" # Uses: 40
"contnauth-leca" # Uses: 33
"cog" # Uses: 21
"cproxtionxy-au" # Uses: 15
"te" # Uses: 7
###### End of recommended dictionary. ######
Done 1957337 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.0rRcZpDRgX corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.GedQWHrMZ5 corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"+\002" # Uses: 1543
"\377\377\377\377\377\377\004\254" # Uses: 1475
"\377\377\377\326" # Uses: 1457
"~atnL" # Uses: 1421
"\252\206\274'" # Uses: 1396
"\177\377\377\377" # Uses: 1352
"\377\377\377\377\377\377\377J" # Uses: 1299
"e\344\366\374" # Uses: 1360
"\013\014\011\011\014\011n0000000000000\272+*" # Uses: 1244
"nt" # Uses: 1333
"\013\011\011\013\011n" # Uses: 1278
"~at.:" # Uses: 1272
"vatn:" # Uses: 1288
"\377\377\377\035" # Uses: 1182
"-00000089 Ov@0+t" # Uses: 1184
"=Lod" # Uses: 1196
"\377t" # Uses: 1259
"\377\2126\200thH6\200thHTen" # Uses: 1173
"\000\000\000\226" # Uses: 1162
"2p-n:" # Uses: 1109
"\377\212`T0T 311oMved" # Uses: 1054
",\001" # Uses: 1147
"~aTn:" # Uses: 1095
"~atn:" # Uses: 1100
"hb" # Uses: 1080
"\000\000\000\005" # Uses: 1091
"\000\000\0014" # Uses: 1072
"000000000000000002000\011c" # Uses: 950
"\001/" # Uses: 1023
"\030atn:" # Uses: 883
"-t" # Uses: 936
"\361&" # Uses: 909
"b0@0" # Uses: 895
"\013\013 +" # Uses: 779
"-000" # Uses: 818
"-000@ed" # Uses: 776
"\003\000\000\000" # Uses: 799
"\013\013" # Uses: 776
"\377\014\354[" # Uses: 745
"\377\377\003:  2" # Uses: 740
"\004\220" # Uses: 698
"~tan:" # Uses: 678
"\377\377\377\377\377\377\377\017" # Uses: 616
"-000@0+" # Uses: 622
"0\001" # Uses: 591
"n\177" # Uses: 639
"~etn:" # Uses: 576
"\377\377\377\377\377\377\377c" # Uses: 552
"\316 1:" # Uses: 568
"\200\377\377\377\377\377\377\370" # Uses: 542
"\013\013\013t$" # Uses: 470
".2 \377p-n:" # Uses: 498
"2\374" # Uses: 459
"T100 O" # Uses: 436
"22" # Uses: 408
"\013\013\013oc" # Uses: 380
"\003\377\377\377\377\377\377\377" # Uses: 397
"h\215\213p:/veai" # Uses: 350
"-00000@ceep-ali~e" # Uses: 324
"\377\377\377\003" # Uses: 314
"htc" # Uses: 302
"\300d" # Uses: 340
"-000900001000000000on: 0T" # Uses: 296
"0000000000000000 00000000000000+*" # Uses: 252
"~at\356:" # Uses: 273
".1 \377p-n:" # Uses: 222
"~a-n:" # Uses: 230
"-0Hd" # Uses: 245
"\002\220" # Uses: 208
"-000900001000000000o\232\305 0T" # Uses: 136
"\014\011\011\011\011\011\011\011\011o" # Uses: 143
"-00\320/a" # Uses: 147
"\000\001\000\000\000\000\000\000" # Uses: 124
"\377\377\377\377\377\377\002\262" # Uses: 106
"\007\000\000\000\000\000\000\000" # Uses: 88
"\002." # Uses: 64
"\377\377\377\377\377\377\377\012" # Uses: 46
"enLe-tngth: 2" # Uses: 21
###### End of recommended dictionary. ######
Done 4169708 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.GedQWHrMZ5 corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.wMuf7uO0C1 corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377_" # Uses: 1624
"\377\377\377\377\377\377\377q" # Uses: 1646
"R\263q\363" # Uses: 1579
"~\000\000\000\000\000\000\000" # Uses: 1496
"\235\377\377\377" # Uses: 1501
"\377\377\377\377\377\377\377\312" # Uses: 1447
"49" # Uses: 1446
"\222\0254\324" # Uses: 1447
"4c" # Uses: 1470
"\001\000\000\004" # Uses: 1401
"\000\000\000\000\000\000\002H" # Uses: 1346
"aW2\356" # Uses: 1393
"\377\377\377\377\377\377\001B" # Uses: 1433
"\377\377\377\377\377\377\377\010" # Uses: 1362
"\323\2576\315" # Uses: 1298
"\264\211\004\312" # Uses: 1302
"\031\307\236\227" # Uses: 1287
"\001\000\000\000\000\000\000\266" # Uses: 1209
"\376\377\377\377\377\377\377\377" # Uses: 1109
"\012\252\252\252\252\252\252\252" # Uses: 1165
"BY\364u" # Uses: 1205
"P\003\000\000\000\000\000\000" # Uses: 1163
"\006\000\000\000" # Uses: 1189
"\321\273d\021" # Uses: 1063
"\377\377\377\377\377\377\004M" # Uses: 1074
"1ntent-\263gth" # Uses: 1116
"\001\001" # Uses: 1052
"11" # Uses: 1059
"\267\364\225l" # Uses: 1014
"teYnt-Lgth;\377\377\377\377\377\377\377\377" # Uses: 997
"\234\376\377\377" # Uses: 1001
"0\323!\\" # Uses: 1004
"\215\376\377\377" # Uses: 928
"\003\333B\016" # Uses: 958
"\377\377\377\377\377\377\006n" # Uses: 944
"\377\377\377\377\377\377\377\001" # Uses: 874
"\005UUUUUUU" # Uses: 829
"\377\011" # Uses: 885
"OK" # Uses: 709
"\2102\210\265" # Uses: 770
"\357\025\207\375" # Uses: 670
"\017\000\000\000\000\000\000\000" # Uses: 673
"990" # Uses: 666
"W\333\301\263" # Uses: 635
"th:" # Uses: 642
"\022\345\246t" # Uses: 616
"\010\000" # Uses: 589
"\220e\022\345" # Uses: 581
"\377\377\377\377\377\377\377?" # Uses: 526
"\204O\224/" # Uses: 556
"\272H\341\223" # Uses: 534
"\377\377\377\377\377\377\377\365" # Uses: 511
"\322\205\216\350" # Uses: 497
"\263200 ?K" # Uses: 455
"\316|\261\027" # Uses: 468
"VUUUUUU\005" # Uses: 440
"\377\377\377\377\377\377\377\004" # Uses: 427
"\2402" # Uses: 416
"\232\376\377\377" # Uses: 394
"\377\377\377\377\377\377\377A" # Uses: 418
"\377\377\377\377\377\377\377\016" # Uses: 429
"/\273B\256" # Uses: 386
"\000\000" # Uses: 375
"\315\366" # Uses: 362
"\013-" # Uses: 302
"\326\273\006\025" # Uses: 269
"\323\364\371\207" # Uses: 285
"\216\037\210\334" # Uses: 260
"\000\000\000\000\000\000\000\005" # Uses: 234
"\012\000\000\000" # Uses: 236
"\000\000\000\000\000\000\000\020" # Uses: 232
"\001\006" # Uses: 231
"\010@" # Uses: 189
"\013T\002\207" # Uses: 139
"\034\000\000\000\000\000\000\000" # Uses: 104
"\3500b\251" # Uses: 73
"\377\377\377\377\377\377\377N" # Uses: 20
"\377\377\377\377\377\377\377\002" # Uses: 17
###### End of recommended dictionary. ######
Done 2875717 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.wMuf7uO0C1 corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.AaeRHvXOF6 corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
#77927277	REDUCE cov: 346 ft: 1205 corp: 333/21Kb lim: 4096 exec/s: 660400 rss: 43Mb L: 1034/1034 MS: 3 EraseBytes-ShuffleBytes-CrossOver-
#78896438	REDUCE cov: 346 ft: 1205 corp: 333/21Kb lim: 4096 exec/s: 662995 rss: 43Mb L: 45/1034 MS: 1 EraseBytes-
#79148629	REDUCE cov: 346 ft: 1205 corp: 333/21Kb lim: 4096 exec/s: 665114 rss: 43Mb L: 50/1034 MS: 1 EraseBytes-
#79212869	REDUCE cov: 346 ft: 1205 corp: 333/21Kb lim: 4096 exec/s: 660107 rss: 43Mb L: 1010/1010 MS: 5 ChangeASCIIInt-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-CMP- DE: "\000\000\000\352"-
#79307538	REDUCE cov: 346 ft: 1205 corp: 333/21Kb lim: 4096 exec/s: 660896 rss: 43Mb L: 50/1010 MS: 4 ChangeASCIIInt-InsertByte-EraseBytes-EraseBytes-
#79836118	DONE   cov: 346 ft: 1205 corp: 333/21Kb lim: 4096 exec/s: 659802 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\000" # Uses: 112681
"\001\000\000\000\000\000\000P" # Uses: 112939
"\177\377\377\377\377\377\377\376" # Uses: 112671
"\000\000\000\000" # Uses: 112680
"\377\377" # Uses: 113689
"\000\000" # Uses: 113057
"\001\000\000\000" # Uses: 112888
"\377\377\377\377" # Uses: 113552
"\001\000" # Uses: 113615
"`\000\000\000\000\000\000\000" # Uses: 112717
"\001\000\000\000\000\000\000r" # Uses: 112360
"x\000\000\000\000\000\000\000" # Uses: 112862
"\001\000\000\000\000\000\000\010" # Uses: 112111
"\014\000\000\000\000\000\000\000" # Uses: 112264
"\000\000\000\000\000\000\000\001" # Uses: 112684
"\002\000\000\000\000\000\000\000" # Uses: 112544
"\003\000\000\000\000\000\000\000" # Uses: 112591
"\377\377\377\377\377\377\377\001" # Uses: 112486
"z\000\000\000\000\000\000\000" # Uses: 112127
"\000\001\000\000\000\000\000\000" # Uses: 111582
"\377\377\377\377\377\377\377\007" # Uses: 112369
"\000\000\000\000\000\000\000\004" # Uses: 111694
"\001\000\000\000\000\000\000\004" # Uses: 111967
"\011\000\000\000\000\000\000\000" # Uses: 112398
"\007\000\000\000\000\000\000\000" # Uses: 111800
"\004\000\000\000" # Uses: 111743
"\000\004\000\000\000\000\000.\003\000D\000" # Uses: 106213
"\334hrom)um.org" # Uses: 106352
"\000\000\000\000\000\000\000.\003\000D\000" # Uses: 106733
"\376\377\377\377\377\377\377\377" # Uses: 110630
"\305\377\377\377" # Uses: 110857
"\006\000\000\000\000\000\000\000" # Uses: 110102
"\000\000\000h" # Uses: 110837
"\376\377\377c" # Uses: 111466
"\001\000\000\000\000\000\000\002" # Uses: 109850
"\000\000\000\000\000\000\000\320" # Uses: 109792
"\334hrnmium.org" # Uses: 105522
"\376\377\377\235" # Uses: 109923
"\377\377\377\377\377\377\377\000" # Uses: 109106
"*]\000\000\000\000\000\000" # Uses: 108758
"\377\377\377\377\377\377\377\003" # Uses: 108016
"\306\377\377\377" # Uses: 109952
"\000\000\001\000\365\000\003\000\004\005\000\000" # Uses: 104589
"\000\000\000\000\000\010\000.\003\000D\000" # Uses: 104285
"\231\377\377\377" # Uses: 108516
"\001\000\000:" # Uses: 108406
"\334hromium.org" # Uses: 103536
"\017\000\000\000\000\000\000\000" # Uses: 106769
"\025\000\000\000\000\000\000\000" # Uses: 105234
"\000\000\000\000\000=\000.\003\000\000\000" # Uses: 101371
"\001\000\000\000\000\000\000\377" # Uses: 104902
"\377\377\377\377\377\377\377\377" # Uses: 104228
"\240\377\377\377" # Uses: 103985
"\001\000\000\000\000\003P\373" # Uses: 103077
"\000\000\000\307" # Uses: 103342
"\030\000\000\000\000\000\000\000" # Uses: 102979
"\000\000\000\000\000\000\000m" # Uses: 101375
"`\000\000\000" # Uses: 101784
"\000\000\000\000\000\000\000\000" # Uses: 100412
"\001\000\000\227" # Uses: 99241
"\377\377\377\226" # Uses: 98753
"\000\000\000\000\000\000\000\203" # Uses: 97869
"\376\377\377\221" # Uses: 98096
":hromium.org" # Uses: 79141
"chromium.org" # Uses: 77953
"\000\000\000\000\000\000\000\022" # Uses: 79491
"\000D\000.\000\001\000\002\000\003\000\004" # Uses: 68001
"j\377\377\377" # Uses: 44348
"`ello" # Uses: 36496
"\000j" # Uses: 23086
"\000\000\000\352" # Uses: 807
###### End of recommended dictionary. ######
Done 79836118 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.AaeRHvXOF6 corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.TlrPiJeJNu corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"sequence" # Uses: 2774
"No" # Uses: 2987
"Nof;ntentType" # Uses: 2702
"NotAfontentTyenc" # Uses: 2594
"Vers\357\273\277{\012/udu" # Uses: 2497
"\001\000\000\000" # Uses: 2855
"\203\256\000\000" # Uses: 2781
"\001\023" # Uses: 2890
"\201\256\000\000" # Uses: 2708
"V\000\000\000\000\000\000\000" # Uses: 2578
"Not" # Uses: 2660
"\000\000\000\000\000\000\000f" # Uses: 2489
"\016\310" # Uses: 2697
"NoontentTyejc" # Uses: 2396
"\377\377\377\377\377\377\377\216" # Uses: 2553
"Versue\357\277\275\357\277\275\357\277\275\357\277\275\357" # Uses: 2322
"Nof;ntentTypece" # Uses: 2275
"\002\377\377\377\377\377\377\377" # Uses: 2368
"N=tAfo\357\277\275" # Uses: 2332
"Vers\357\273\277{\012/uduence" # Uses: 2059
"VersuenceType" # Uses: 2143
"\000\013" # Uses: 2439
"Con" # Uses: 2334
"NotAfontentTyence" # Uses: 2007
"Vce" # Uses: 2361
"\377\377\377\377\377\377\377\015" # Uses: 2129
"NotAfontentTyenctTyenNot)Afo" # Uses: 1872
"\000\000\000\000\000\000\000\374" # Uses: 2045
"\373\377\377\377" # Uses: 2250
"\000\000\000\000\000\000\000\232" # Uses: 2069
"\000\000\000\200\000\000\000\000" # Uses: 2028
"Versucnc" # Uses: 1952
"Versucnce" # Uses: 1847
"\204\377\377\377" # Uses: 2028
"NotAntentType" # Uses: 1847
"NfoontentTypece" # Uses: 1873
"NotAfon\357\277\275\357\277" # Uses: 1760
"\000\000\000\004" # Uses: 1946
"Ce" # Uses: 1910
"\001\000\000\000\000\000\000\016" # Uses: 1751
"NofontentTypenten" # Uses: 1556
"NotAfoten" # Uses: 1606
"NofontentTypece" # Uses: 1577
"t\357\277\275" # Uses: 1712
"\001\000\000\000\000\000\001m" # Uses: 1614
"Bl}ter" # Uses: 1707
"\012\000\000\000" # Uses: 1706
"\017\000\000\000\000\000\000\000" # Uses: 1517
"NofotentType" # Uses: 1574
"\333\377\377\377" # Uses: 1671
"ContT" # Uses: 1644
"\376\377\377\177\000\000\000\000" # Uses: 1459
"\252\011\000\000\000\000\000\000" # Uses: 1473
"\377\377\377\377\377\377\377\033" # Uses: 1432
"\005\000\000\000\000\000\000\000" # Uses: 1423
"\030\000\000\000\000\000\000\000" # Uses: 1306
"Nof\357\277\275ntentTypece" # Uses: 1328
"Verscnuee" # Uses: 1294
"null07" # Uses: 1264
"NotAfonteapp" # Uses: 1196
"NotAf\357\277\275\357\277\275\357\277\275\357\277\275app" # Uses: 1154
"\004\000" # Uses: 1218
"\000\000\000\000\000\000\000&" # Uses: 1126
"\326\377\377\377" # Uses: 1165
"l\363\177g" # Uses: 1112
"p\376\377\377" # Uses: 1083
"Ver)s" # Uses: 1063
"\360\377\377\377" # Uses: 976
"\377\377\377\377\377\377\377\027" # Uses: 749
"Ve\357\277\275\357\277\275" # Uses: 588
"\006\000" # Uses: 540
"No{" # Uses: 511
"Vers\357\277\275]\357\277\275" # Uses: 418
"\377\377\376h" # Uses: 434
"\001\000*'x\004A\014" # Uses: 313
"\377\377\376p" # Uses: 236
"NotAf\357\277\275\357\277\275\357\277" # Uses: 114
"NotAfontType" # Uses: 82
###### End of recommended dictionary. ######
Done 8447828 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.TlrPiJeJNu corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.O7YwzRKYvo corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#3550532	REDUCE cov: 187 ft: 596 corp: 102/26Kb lim: 4096 exec/s: 72459 rss: 42Mb L: 673/1637 MS: 5 ChangeByte-InsertByte-InsertByte-InsertByte-EraseBytes-
#3554894	REDUCE cov: 187 ft: 596 corp: 102/26Kb lim: 4096 exec/s: 72548 rss: 42Mb L: 631/1637 MS: 2 CopyPart-EraseBytes-
#3609767	REDUCE cov: 187 ft: 596 corp: 102/26Kb lim: 4096 exec/s: 72195 rss: 42Mb L: 589/1637 MS: 3 InsertRepeatedBytes-ChangeBit-EraseBytes-
#3715937	REDUCE cov: 187 ft: 596 corp: 102/26Kb lim: 4096 exec/s: 72861 rss: 42Mb L: 96/1637 MS: 5 InsertRepeatedBytes-ChangeBit-ChangeBinInt-CrossOver-EraseBytes-
#3719318	REDUCE cov: 187 ft: 596 corp: 102/26Kb lim: 4096 exec/s: 71525 rss: 42Mb L: 553/1637 MS: 1 EraseBytes-
#3796587	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71633 rss: 42Mb L: 1120/1637 MS: 4 ChangeByte-PersAutoDict-ChangeASCIIInt-CopyPart- DE: "\001\000\000\000\000\000\000\012"-
#4123356	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71092 rss: 42Mb L: 1057/1637 MS: 4 ChangeASCIIInt-CopyPart-EraseBytes-InsertRepeatedBytes-
#4191578	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71043 rss: 42Mb L: 350/1637 MS: 2 CMP-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#4192759	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71063 rss: 42Mb L: 340/1637 MS: 1 CrossOver-
#4192816	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71064 rss: 42Mb L: 277/1637 MS: 2 InsertByte-EraseBytes-
#4194304	pulse  cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71089 rss: 42Mb
#4197126	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71137 rss: 42Mb L: 232/1637 MS: 5 CrossOver-ChangeASCIIInt-CrossOver-CMP-EraseBytes- DE: "\263\255\217v;*\000\000"-
#4207104	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71306 rss: 42Mb L: 230/1637 MS: 3 InsertByte-InsertRepeatedBytes-EraseBytes-
#4208649	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71333 rss: 42Mb L: 225/1637 MS: 5 ChangeByte-ChangeBinInt-CMP-CMP-EraseBytes- DE: "\020\000\000\000\000\000\000\000"-"\033\000"-
#4240132	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71866 rss: 42Mb L: 224/1637 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#4625054	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71154 rss: 42Mb L: 552/1637 MS: 2 EraseBytes-InsertRepeatedBytes-
#4726146	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71608 rss: 42Mb L: 1632/1632 MS: 2 InsertByte-EraseBytes-
#4998812	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71411 rss: 42Mb L: 672/1632 MS: 1 EraseBytes-
#5161599	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71688 rss: 42Mb L: 551/1632 MS: 2 EraseBytes-CMP- DE: "VUUUUUU\005"-
#5479575	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71163 rss: 42Mb L: 548/1632 MS: 1 EraseBytes-
#5671836	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70897 rss: 42Mb L: 1056/1632 MS: 1 EraseBytes-
#7385161	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71011 rss: 42Mb L: 330/1632 MS: 5 ChangeBinInt-ShuffleBytes-ChangeBinInt-ChangeBinInt-EraseBytes-
#7409889	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70570 rss: 42Mb L: 321/1632 MS: 3 InsertByte-ChangeBit-EraseBytes-
#7428209	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70744 rss: 42Mb L: 320/1632 MS: 5 ChangeBinInt-CrossOver-ChangeBit-ShuffleBytes-EraseBytes-
#7430226	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70764 rss: 42Mb L: 276/1632 MS: 2 InsertByte-EraseBytes-
#7430400	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70765 rss: 42Mb L: 252/1632 MS: 4 InsertRepeatedBytes-CrossOver-CopyPart-EraseBytes-
#7430750	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70769 rss: 42Mb L: 236/1632 MS: 5 EraseBytes-ShuffleBytes-ChangeASCIIInt-InsertByte-InsertRepeatedBytes-
#7453223	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70983 rss: 42Mb L: 226/1632 MS: 3 CrossOver-EraseBytes-PersAutoDict- DE: "`\000\000\000\000\000\000\000"-
#7494595	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70703 rss: 42Mb L: 224/1632 MS: 2 ChangeByte-EraseBytes-
#7745305	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 71057 rss: 42Mb L: 544/1632 MS: 5 ChangeBit-ChangeBit-ChangeASCIIInt-EraseBytes-InsertByte-
#7868625	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70888 rss: 42Mb L: 1627/1627 MS: 5 EraseBytes-ChangeBit-ShuffleBytes-ChangeBit-ChangeASCIIInt-
#8388608	pulse  cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70492 rss: 42Mb
#8423715	REDUCE cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70787 rss: 42Mb L: 1604/1604 MS: 5 ChangeBit-EraseBytes-ShuffleBytes-ShuffleBytes-InsertRepeatedBytes-
#8521785	DONE   cov: 187 ft: 598 corp: 103/27Kb lim: 4096 exec/s: 70427 rss: 42Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 19312
"\000\000\000\000\000\000\000\037" # Uses: 19428
"^\000\000\000\000\000\000\000" # Uses: 19444
"\001\000\000\000" # Uses: 19266
"\377\377\377\377" # Uses: 19204
"\003\000" # Uses: 19402
"\377\377\377\007" # Uses: 19209
"\367\000\000\000\000\000\000\000" # Uses: 19396
"\031\000\000\000\000\000\000\000" # Uses: 19131
"\340\021x;;*\000\000" # Uses: 18959
"\001\000\000\000\000\000\000\005" # Uses: 19384
"\000\000\000\000" # Uses: 19373
"\240Fz;;*\000\000" # Uses: 19384
"\377\031" # Uses: 19226
"\000\000\000\000\000\000\000Y" # Uses: 19381
"\011\000\000\000\000\000\000\000" # Uses: 19377
"\010\000\000\000\000\000\000\000" # Uses: 19342
"\001\000\000\000\000\000\000\012" # Uses: 19179
"\002\000\000\000" # Uses: 19217
"\377\000" # Uses: 19391
"`\000\000\000\000\000\000\000" # Uses: 19498
"\001\000" # Uses: 19515
"\000\000" # Uses: 19343
"\000\000\000\001" # Uses: 19343
"\010\000" # Uses: 19072
"\010\377\377\377\377\377\377\377" # Uses: 18982
"\017\000\000\000\000\000\000\000" # Uses: 19204
"\377\377\377\377\377\377\377\010" # Uses: 19080
"htuA" # Uses: 19089
"\007\000\000\000\000\000\000\000" # Uses: 18991
"\007\377\377\377\377\377\377\377" # Uses: 19022
"\012\252\252\252\252\252\252\252" # Uses: 19012
"\000\000\000\000\000\000\000\005" # Uses: 18992
"\001\000\000\000\000\000\000\010" # Uses: 19106
"\000\000\000\376" # Uses: 18899
"\377\377\377\377\377\377\377\000" # Uses: 18635
"\000\000*;;v\301!" # Uses: 13834
"tneG" # Uses: 12539
"\377\377\377\377\377\377\377\377" # Uses: 8954
"\263\255\217v;*\000\000" # Uses: 9040
"\020\000\000\000\000\000\000\000" # Uses: 8982
"\033\000" # Uses: 8995
"VUUUUUU\005" # Uses: 7096
###### End of recommended dictionary. ######
Done 8521785 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.O7YwzRKYvo corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.NYmF3Vy1I3 corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#8267600	REDUCE cov: 435 ft: 692 corp: 123/14169b lim: 4096 exec/s: 92894 rss: 42Mb L: 831/2830 MS: 2 InsertRepeatedBytes-EraseBytes-
#8388608	pulse  cov: 435 ft: 692 corp: 123/14169b lim: 4096 exec/s: 93206 rss: 42Mb
#8436022	REDUCE cov: 435 ft: 692 corp: 123/14167b lim: 4096 exec/s: 92703 rss: 42Mb L: 185/2830 MS: 2 InsertByte-EraseBytes-
#8459183	REDUCE cov: 435 ft: 692 corp: 123/14150b lim: 4096 exec/s: 92958 rss: 42Mb L: 814/2830 MS: 1 EraseBytes-
#8593446	REDUCE cov: 435 ft: 692 corp: 123/14147b lim: 4096 exec/s: 93407 rss: 42Mb L: 811/2830 MS: 3 InsertRepeatedBytes-PersAutoDict-EraseBytes- DE: "0G\006\012+\006\001\004\001\202\332K/\001\01494398046511103.16261.92274599.211106232516"-
#8611007	REDUCE cov: 435 ft: 692 corp: 123/14140b lim: 4096 exec/s: 93597 rss: 42Mb L: 193/2830 MS: 1 EraseBytes-
#8622319	REDUCE cov: 435 ft: 692 corp: 123/14139b lim: 4096 exec/s: 92713 rss: 42Mb L: 84/2830 MS: 2 InsertByte-EraseBytes-
#8765951	REDUCE cov: 435 ft: 692 corp: 123/14138b lim: 4096 exec/s: 93254 rss: 42Mb L: 545/2830 MS: 2 ChangeByte-EraseBytes-
#8841748	REDUCE cov: 435 ft: 692 corp: 123/14137b lim: 4096 exec/s: 93071 rss: 42Mb L: 49/2830 MS: 2 ChangeBit-EraseBytes-
#9003591	REDUCE cov: 435 ft: 692 corp: 123/14135b lim: 4096 exec/s: 92820 rss: 42Mb L: 205/2830 MS: 3 CMP-ChangeBit-EraseBytes- DE: "+\006\001\004\001\202\332K/\001\01483047331081234.37.34359738240.4398046511039.4"-
#9007583	REDUCE cov: 435 ft: 692 corp: 123/14121b lim: 4096 exec/s: 92861 rss: 42Mb L: 531/2830 MS: 2 InsertByte-EraseBytes-
#9038409	REDUCE cov: 435 ft: 692 corp: 123/14120b lim: 4096 exec/s: 93179 rss: 42Mb L: 192/2830 MS: 1 EraseBytes-
#9039240	REDUCE cov: 435 ft: 692 corp: 123/14116b lim: 4096 exec/s: 93188 rss: 42Mb L: 188/2830 MS: 1 EraseBytes-
#9121661	REDUCE cov: 435 ft: 692 corp: 123/14105b lim: 4096 exec/s: 93078 rss: 42Mb L: 180/2830 MS: 1 EraseBytes-
#9185792	REDUCE cov: 435 ft: 692 corp: 123/14104b lim: 4096 exec/s: 92785 rss: 42Mb L: 84/2830 MS: 1 EraseBytes-
#9290828	REDUCE cov: 435 ft: 692 corp: 123/14103b lim: 4096 exec/s: 92908 rss: 42Mb L: 184/2830 MS: 1 EraseBytes-
#9332344	REDUCE cov: 435 ft: 692 corp: 123/14099b lim: 4096 exec/s: 93323 rss: 42Mb L: 201/2830 MS: 1 EraseBytes-
#9373447	REDUCE cov: 435 ft: 692 corp: 123/14070b lim: 4096 exec/s: 92806 rss: 42Mb L: 782/2830 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#9426896	REDUCE cov: 435 ft: 692 corp: 123/14064b lim: 4096 exec/s: 92420 rss: 42Mb L: 182/2830 MS: 4 ChangeBinInt-ChangeBinInt-ChangeBit-EraseBytes-
#9482567	REDUCE cov: 435 ft: 692 corp: 123/14056b lim: 4096 exec/s: 92966 rss: 42Mb L: 174/2830 MS: 1 EraseBytes-
#9550756	REDUCE cov: 435 ft: 692 corp: 123/14054b lim: 4096 exec/s: 92725 rss: 42Mb L: 172/2830 MS: 4 ShuffleBytes-ShuffleBytes-CrossOver-EraseBytes-
#9565855	REDUCE cov: 435 ft: 692 corp: 123/14022b lim: 4096 exec/s: 92872 rss: 42Mb L: 410/2830 MS: 4 CopyPart-CopyPart-ChangeBit-EraseBytes-
#9586896	REDUCE cov: 435 ft: 692 corp: 123/14020b lim: 4096 exec/s: 93076 rss: 42Mb L: 170/2830 MS: 1 EraseBytes-
#9832527	REDUCE cov: 435 ft: 692 corp: 123/14018b lim: 4096 exec/s: 92759 rss: 42Mb L: 168/2830 MS: 1 EraseBytes-
#9862299	REDUCE cov: 435 ft: 692 corp: 123/14013b lim: 4096 exec/s: 93040 rss: 42Mb L: 175/2830 MS: 2 ChangeBit-EraseBytes-
#10009420	REDUCE cov: 435 ft: 692 corp: 123/14009b lim: 4096 exec/s: 92679 rss: 42Mb L: 164/2830 MS: 1 EraseBytes-
#10039292	REDUCE cov: 435 ft: 692 corp: 123/13998b lim: 4096 exec/s: 92956 rss: 42Mb L: 194/2830 MS: 2 CrossOver-EraseBytes-
#10084136	REDUCE cov: 435 ft: 692 corp: 123/13945b lim: 4096 exec/s: 92515 rss: 42Mb L: 729/2830 MS: 4 ChangeASCIIInt-InsertByte-ChangeASCIIInt-EraseBytes-
#10118927	REDUCE cov: 435 ft: 692 corp: 123/13944b lim: 4096 exec/s: 92834 rss: 42Mb L: 48/2830 MS: 1 EraseBytes-
#10141958	REDUCE cov: 435 ft: 692 corp: 123/13943b lim: 4096 exec/s: 93045 rss: 42Mb L: 157/2830 MS: 1 EraseBytes-
#10162160	REDUCE cov: 435 ft: 692 corp: 123/13930b lim: 4096 exec/s: 92383 rss: 42Mb L: 518/2830 MS: 2 PersAutoDict-EraseBytes- DE: "\370\377\377\377"-
#10244952	REDUCE cov: 435 ft: 692 corp: 123/13929b lim: 4096 exec/s: 92296 rss: 42Mb L: 65/2830 MS: 2 ChangeBinInt-EraseBytes-
#10259497	REDUCE cov: 435 ft: 692 corp: 123/13928b lim: 4096 exec/s: 92427 rss: 42Mb L: 33/2830 MS: 5 CMP-ShuffleBytes-CopyPart-EraseBytes-CopyPart- DE: "\001\000\000\000\000\000\000\000"-
#10468639	REDUCE cov: 435 ft: 692 corp: 123/13902b lim: 4096 exec/s: 92642 rss: 42Mb L: 492/2830 MS: 2 ShuffleBytes-EraseBytes-
#10557245	REDUCE cov: 435 ft: 692 corp: 123/13898b lim: 4096 exec/s: 92607 rss: 42Mb L: 190/2830 MS: 1 EraseBytes-
#10690366	REDUCE cov: 435 ft: 692 corp: 123/13896b lim: 4096 exec/s: 92959 rss: 42Mb L: 188/2830 MS: 1 EraseBytes-
#10742555	REDUCE cov: 435 ft: 692 corp: 123/13895b lim: 4096 exec/s: 92608 rss: 42Mb L: 10/2830 MS: 4 ChangeByte-CMP-EraseBytes-CopyPart- DE: "\011\000"-
#10770727	REDUCE cov: 435 ft: 692 corp: 123/13894b lim: 4096 exec/s: 92851 rss: 42Mb L: 13/2830 MS: 2 EraseBytes-CopyPart-
#10813048	REDUCE cov: 435 ft: 692 corp: 123/13890b lim: 4096 exec/s: 92419 rss: 42Mb L: 160/2830 MS: 1 EraseBytes-
#10854700	REDUCE cov: 435 ft: 692 corp: 123/13889b lim: 4096 exec/s: 92775 rss: 42Mb L: 159/2830 MS: 2 ShuffleBytes-EraseBytes-
#10858827	REDUCE cov: 435 ft: 692 corp: 123/13887b lim: 4096 exec/s: 92810 rss: 42Mb L: 124/2830 MS: 2 ChangeByte-EraseBytes-
#10948928	REDUCE cov: 435 ft: 692 corp: 123/13884b lim: 4096 exec/s: 92787 rss: 42Mb L: 156/2830 MS: 1 EraseBytes-
#11020889	REDUCE cov: 435 ft: 692 corp: 123/13877b lim: 4096 exec/s: 92612 rss: 42Mb L: 2084/2830 MS: 1 EraseBytes-
#11120266	REDUCE cov: 435 ft: 692 corp: 123/13872b lim: 4096 exec/s: 92668 rss: 42Mb L: 151/2830 MS: 2 EraseBytes-InsertByte-
#11148096	DONE   cov: 435 ft: 692 corp: 123/13872b lim: 4096 exec/s: 92133 rss: 42Mb
###### Recommended dictionary. ######
"\003\000\000\000\000\000\000\000" # Uses: 35795
"\001\000\000\000\000\000\000!" # Uses: 35787
"\377\377\377\377\377\377\377\377" # Uses: 35739
"\373\377\377\377" # Uses: 38296
"\377\377\377\031" # Uses: 38411
"\000\000\000\000\000\000\000\004" # Uses: 36054
"1.0.0.0.0.0.0.33" # Uses: 31928
"\377\377\377\377\377\377\377\032" # Uses: 36402
"\001\000\000\032" # Uses: 38080
"\377\377\377\377" # Uses: 37915
"75.3161481675136.43.35" # Uses: 29217
"\002\000\000\000\000\000\000\000" # Uses: 35584
"1\022" # Uses: 38914
"\021\000\000\000\000\000\000\000" # Uses: 35821
"1507328.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0." # Uses: 24276
"\000\000\000\000\000\000\000\000" # Uses: 35416
"\370\377\377\377" # Uses: 37686
"\001\000\000\000\000\000\001\251" # Uses: 34286
"0G\006\012+\006\001\004\001\202\332K/\001\01494398046511103.16261.92274599.211106232516" # Uses: 23961
"\201\000\000\000" # Uses: 36662
"\377\377\377\377\377\377\006\012" # Uses: 34403
"\023115.1.1.1.2.840.499726684242979858.3047465298962.34277305362.26" # Uses: 22254
"\001\000\000\036" # Uses: 30834
"q\000\000\000\000\000\000\000" # Uses: 28549
"j\013\000\000\000\000\000\000" # Uses: 25961
"\001\000\000\000\000\000\000C" # Uses: 21705
"\001\000" # Uses: 23822
"256449408.0.0.0.0.0.0" # Uses: 16680
"\377\177" # Uses: 18851
"+\006\001\004\001\202\332K/\001\01483047331081234.37.34359738240.4398046511039.4" # Uses: 4212
"\001\000\000\000\000\000\000\000" # Uses: 2473
"\011\000" # Uses: 1168
###### End of recommended dictionary. ######
Done 11148096 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.NYmF3Vy1I3 corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.bbGQRx5xL5 corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 121
```
"\004\000\000\200" # Uses: 41924
"\0200\010" # Uses: 42308
"ca\000\000\000\000rnia" # Uses: 41810
"\027\000\000\000" # Uses: 41812
"H\000\000\000\000\000\000\000" # Uses: 41780
"\005\000\000\240" # Uses: 41419
"\004\000\000" # Uses: 41806
"A\000\000\016" # Uses: 41390
"\024\000\000\000\000\000\000\000" # Uses: 40798
"@\000\000\003" # Uses: 41250
"\017\000\000 " # Uses: 40971
"\001\010" # Uses: 41086
"\001\000\000\000\000\000\000\177" # Uses: 41112
"U\004\022" # Uses: 40808
"\377\377\377\177" # Uses: 40907
"\012\000\000@" # Uses: 40672
"\037\000\000\000\000\000\000\000" # Uses: 40218
"\001\000\000\000\000\000\000\031" # Uses: 39880
"\377\377\377\377\377\377\377\001" # Uses: 39513
"@\000\000\032" # Uses: 39809
"U\006\010" # Uses: 39614
"\376\357\010\000" # Uses: 39899
"\001\021" # Uses: 39579
"\012\000" # Uses: 39945
"\365\004\010" # Uses: 40020
"\005\000\000\000\000\000\000\000" # Uses: 39114
"E\004\006" # Uses: 38916
"?\000\000\001" # Uses: 38854
"\377\032" # Uses: 39041
"\000\030" # Uses: 38479
"\377\377\377\377\377\377\377P" # Uses: 37744
"A\000\000\012" # Uses: 37632
"\000\001" # Uses: 37465
"\027\000\000@" # Uses: 36917
"\377\021" # Uses: 36778
"\375\320" # Uses: 36902
"\000\000\011\004" # Uses: 36381
"\224\000\000\000" # Uses: 36364
"?\000\000\025" # Uses: 36806
"\001\000\000\000\000\000\001\231" # Uses: 36270
"\036\001\000\000\000\000\000\000" # Uses: 36334
"\236\001\000\000" # Uses: 35905
"\025\000\000@" # Uses: 35306
"lx.lxO" # Uses: 32570
"jp" # Uses: 31487
"A\000\000\015" # Uses: 31579
"U\010\006" # Uses: 31754
"U\253\006" # Uses: 31627
".lxN" # Uses: 31699
"c\000\000\000\000\000\000\003u\004" # Uses: 31611
"u=" # Uses: 30500
"U\374\365" # Uses: 30582
"\000\000\000\004" # Uses: 30349
"c\000\000\000\000\000\000\003\004\007" # Uses: 29658
"\240\000\000\003" # Uses: 28455
"\001\000\000\000\000\000\000\026" # Uses: 27844
"\003\000\000\000\000\000\000\000" # Uses: 27851
"\000\000\000\000\000\000wI" # Uses: 27667
"\013\000\000\000" # Uses: 28021
"U\000\006" # Uses: 26617
"?s" # Uses: 26461
"\000\024" # Uses: 25505
"\376\377\377\377" # Uses: 25413
"\200\000\000\010" # Uses: 23626
"U\006\006" # Uses: 22858
"\026\000\000@" # Uses: 22758
"\377\377\377\377\377\377\000\247" # Uses: 20792
"\002\000\000\200" # Uses: 20922
"\253\373\371" # Uses: 19838
"\201\000\000\000" # Uses: 17583
"\243\021" # Uses: 17851
"\000\000\000\000\000\000\000\021" # Uses: 15644
"\000\000\000\240" # Uses: 15566
"U\004\026" # Uses: 11084
"@\000\000\012" # Uses: 9980
"U\371\371" # Uses: 8167
"?\000\000\017" # Uses: 7789
"\027\001\000\000" # Uses: 2367
###### End of recommended dictionary. ######
Done 67519194 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.bbGQRx5xL5 corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.KT7ngimukG corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#74389517	REDUCE cov: 723 ft: 1859 corp: 652/62Kb lim: 4580 exec/s: 664192 rss: 43Mb L: 280/541 MS: 2 CrossOver-CrossOver-
#74446248	NEW    cov: 723 ft: 1860 corp: 653/63Kb lim: 4580 exec/s: 664698 rss: 43Mb L: 103/541 MS: 1 CopyPart-
#74468185	REDUCE cov: 723 ft: 1860 corp: 653/63Kb lim: 4580 exec/s: 659010 rss: 43Mb L: 58/541 MS: 2 EraseBytes-PersAutoDict- DE: "#\000\000\000\000\000\000\000"-
#74894030	REDUCE cov: 723 ft: 1860 corp: 653/63Kb lim: 4580 exec/s: 662779 rss: 43Mb L: 57/541 MS: 5 ChangeBit-ChangeBinInt-ChangeBinInt-ChangeBinInt-EraseBytes-
#75331527	REDUCE cov: 723 ft: 1860 corp: 653/63Kb lim: 4580 exec/s: 660802 rss: 43Mb L: 56/541 MS: 2 EraseBytes-ChangeBinInt-
#75415863	NEW    cov: 723 ft: 1861 corp: 654/63Kb lim: 4580 exec/s: 661542 rss: 43Mb L: 280/541 MS: 1 CopyPart-
#75880469	NEW    cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 659830 rss: 43Mb L: 280/541 MS: 1 CopyPart-
#75980364	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 660698 rss: 43Mb L: 81/541 MS: 5 ChangeASCIIInt-ChangeBit-EraseBytes-ChangeBinInt-ChangeBinInt-
#76717808	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 661360 rss: 43Mb L: 77/541 MS: 4 EraseBytes-ChangeASCIIInt-ChangeByte-CMP- DE: "6\000\000\000\000\000\000\000"-
#76779155	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 661889 rss: 43Mb L: 335/541 MS: 2 ShuffleBytes-EraseBytes-
#78133247	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 662146 rss: 43Mb L: 70/541 MS: 2 EraseBytes-ChangeByte-
#78258772	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 663209 rss: 43Mb L: 101/541 MS: 5 ChangeBit-EraseBytes-ChangeByte-ShuffleBytes-InsertByte-
#78369080	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 658563 rss: 43Mb L: 75/541 MS: 3 ShuffleBytes-ChangeASCIIInt-EraseBytes-
#78552446	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 660104 rss: 43Mb L: 194/541 MS: 1 EraseBytes-
#78873019	REDUCE cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 662798 rss: 43Mb L: 77/541 MS: 3 EraseBytes-ChangeBinInt-ChangeASCIIInt-
#79564519	DONE   cov: 723 ft: 1862 corp: 655/63Kb lim: 4580 exec/s: 657558 rss: 43Mb
###### Recommended dictionary. ######
"\021\000\000\000\000\000\000\000" # Uses: 180026
"\202NP\021" # Uses: 174630
"\000\000\000\000\000\000\000\004" # Uses: 174792
"\000\000\000\000\000\000\000\000" # Uses: 174954
"\377\000Is" # Uses: 174958
"\015\000\000\000\000\000\000\000" # Uses: 174824
"3\000\000\000\000\000\000\000" # Uses: 175046
"\"\000\000\000\000\000\000\000" # Uses: 174531
"\000\000\000\000\000\000\000\001" # Uses: 174221
"ONCA" # Uses: 173595
"B\000A\"" # Uses: 172815
"ONC=" # Uses: 173070
"QNC<" # Uses: 172289
")\000\000\000\000\000\000\000" # Uses: 171934
"JCNP" # Uses: 171834
"-\000\000\000\000\000\000\000" # Uses: 170586
"\273\274\274\274" # Uses: 172094
"\011\000\000\000\000\000\000\000" # Uses: 169411
"PNCJ" # Uses: 168709
"7\000\000\000\000\000\000\000" # Uses: 167110
"\001\000\000\000\000\000\000}" # Uses: 165517
"QNCA" # Uses: 164917
"\005\000\000\000\000\000\000\000" # Uses: 165164
"\010\000\000\000\000\000\000\000" # Uses: 165229
"\377\377\377\377\377\377\377\020" # Uses: 164171
"\377\377\377\377\377\377\377\003" # Uses: 163721
"\377\377\377\007" # Uses: 161767
"\002\000\000\000\000\000\000\000" # Uses: 155842
"yyyz" # Uses: 151728
"xxxx" # Uses: 151493
"\001\000\000\000\000\000\000l" # Uses: 147799
"\377\377\377\377\377\377\377\023" # Uses: 147648
"\376\377\377\377\377\377\377\377" # Uses: 147304
"\250\000\253\253" # Uses: 134403
":\000\000\000\000\000\000\000" # Uses: 133308
"\001\000\000\000\000\000\000\001" # Uses: 131620
"PNCA" # Uses: 127839
"I\000\000\000\000\000\000\000" # Uses: 125497
"\377\377\377\377\377\377\377\212" # Uses: 111316
"\377\377\377\377\377\377\377." # Uses: 98303
"*\000\000\000\000\000\000\000" # Uses: 96873
"\266\332z'\000\000\000\000" # Uses: 90828
"5\001\000\000\000\000\000\000" # Uses: 90376
"\377\377\377\377" # Uses: 90840
"\271\000\000\000\000\000\000\000" # Uses: 80580
"-,,," # Uses: 77049
"\004\000\000\000\000\000\000\000" # Uses: 76360
"5\000\000\000\000\000\000\000" # Uses: 70536
"\006\002\000\000\000\000\000\000" # Uses: 67979
"ONC\362" # Uses: 59859
"\257\000\000\000\000\000\000\000" # Uses: 58098
"\177\000\000\000\000\000\000\000" # Uses: 50870
"\377\377\377\377\377\377\377\036" # Uses: 33223
"#\000\000\000\000\000\000\000" # Uses: 30688
"\026ACN" # Uses: 29634
"'+\002\000\000\000\000\000" # Uses: 24552
"M\000\000\000\000\000\000\000" # Uses: 23883
",\000\000\000\000\000\000\000" # Uses: 11876
"\355\000\000\000\000\000\000\000" # Uses: 10959
"\016\000\000\000\000\000\000\000" # Uses: 9845
"6\000\000\000\000\000\000\000" # Uses: 4363
###### End of recommended dictionary. ######
Done 79564519 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.KT7ngimukG corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.oGzt8wefVe corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\011\000\000\000\000\000\000\000" # Uses: 5503
"*\252\252\252\252\252\252\253" # Uses: 5583
"\016\000\000\000\000\000\000\000" # Uses: 5504
"q\000\000\000\000\000\000\000" # Uses: 5503
"\377\377\377\377\377\377\377\027" # Uses: 5540
"\000\000\000\000\000\000\001\375" # Uses: 5410
"\006\000\000\000\000\000\000\000" # Uses: 5457
"\001\000\000\000\000\000\000\002" # Uses: 5274
"\021\000\000\000\000\000\000\000" # Uses: 5299
"\032\000\000\000\000\000\000\000" # Uses: 5248
"\014\000\000\000\000\000\000\000" # Uses: 5194
"\000\000\000\000\000\000\000k" # Uses: 5312
"VUUUUUUU" # Uses: 5351
"\001\000\000\000\000\000\000\010" # Uses: 5247
"\000\000\000\000\000\000\000\017" # Uses: 5335
"\001\000\000\000\000\000\000\020" # Uses: 5240
"\377\377\377\377\377\377\377\017" # Uses: 5152
"\377\377\377\377\377\377\377\037" # Uses: 5269
"\020\000\000\000\000\000\000\000" # Uses: 5039
"l\000\000\000\000\000\000\000" # Uses: 5163
"\201\000\000\000\000\000\000\000" # Uses: 5090
"\000\000\000\000\000\000\000\005" # Uses: 5202
"\000\000\000\000\000\000\000R" # Uses: 5109
"\001\000\000\000\000\000\000\036" # Uses: 5027
"\000\000\000\000\000\000\000\010" # Uses: 4927
"\001\000\000\000\000\000\000\013" # Uses: 4986
"\001\000\000\000\000\000\000\034" # Uses: 5083
"\001\000\000\000\000\000\000\005" # Uses: 4942
"\001\000\000\000\000\000\000\014" # Uses: 4910
"\377\377\377\377\377\377\377\016" # Uses: 4874
"\377\377\377\377\377\377\377\001" # Uses: 4856
"\377\377\377\377\377\377\3777" # Uses: 4654
"\001\000\000\000\000\000\000*" # Uses: 4656
"\001\000\000\000\000\000\000V" # Uses: 4742
"\004\000" # Uses: 4571
"\001\000\000\000\000\000\000\021" # Uses: 4659
"\377\377\377\377\377\377\377\006" # Uses: 4543
"\022\000\000\000\000\000\000\000" # Uses: 4524
"X\000\000\000\000\000\000\000" # Uses: 4436
"\000\000\000\000\000\000\001%" # Uses: 4173
"\352\000\000\000\000\000\000\000" # Uses: 4213
"@\000\000\000\000\000\000\000" # Uses: 4260
"\200\000\000\000\000\000\000\000" # Uses: 4121
"\000\000\000\000\000\000\000\034" # Uses: 4126
"\377\377\377\377\377\377\377/" # Uses: 4002
"\377\377\377\377\377\377\377\032" # Uses: 3593
"\001\000\000\000\000\000\000\016" # Uses: 3671
"\355\000\000\000\000\000\000\000" # Uses: 3610
"\002\000" # Uses: 3416
"\264\001\000\000\000\000\000\000" # Uses: 3425
"\000\000\000\000\000\000\000\006" # Uses: 3285
"\000\000\000\000\000\000\000Z" # Uses: 3250
"\002\000\000\000" # Uses: 3141
"\003\000\000\000" # Uses: 3212
"\001\000\000\000\000\000\000\030" # Uses: 3125
"\357p\013\000\000\000\000\000" # Uses: 2878
"\013\000\000\000\000\000\000\000" # Uses: 2933
"\001\000\000\000\000\000\000\011" # Uses: 2901
"\377\377\377\377\377\377\377\177" # Uses: 2894
"\001\000\000\000\000\000\000\003" # Uses: 2735
"\000\000\000\000\000\000\000%" # Uses: 2696
"\367\377\377\377\377\377\377\177" # Uses: 2576
".\000\000\000\000\000\000\000" # Uses: 2334
"T\000\000\000\000\000\000\000" # Uses: 2287
"_\000\000\000\000\000\000\000" # Uses: 1697
"~\377\377\377\377\377\377\377" # Uses: 1751
"\001\000\000\000\000\000\000\007" # Uses: 1691
"\001\000\000\000\000\000\000\006" # Uses: 1651
"\000\000\000\000\000\000\000\002" # Uses: 1380
"_\002\000\000\000\000\000\000" # Uses: 1353
"A\000\000\000\000\000\000\000" # Uses: 1109
"\377\000\000\000\000\000\000\000" # Uses: 1018
"C\000\000\000\000\000\000\000" # Uses: 820
"[\000\000\000\000\000\000\000" # Uses: 757
"n\000\000\000\000\000\000\000" # Uses: 789
"\000\000\000\000\000\000\000\014" # Uses: 734
"\015\000\000\000\000\000\000\000" # Uses: 401
":\000\000\000\000\000\000\000" # Uses: 9
###### End of recommended dictionary. ######
Done 12643864 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.oGzt8wefVe corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.JAUcBXyOap corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\002\016" # Uses: 4545
"\001\000\000\000\000\000\000B" # Uses: 4372
"\000\000\000\032" # Uses: 4465
"\001\000\000\000\000\000\000\010" # Uses: 4350
"\377\377\377\377\377\377\001\252" # Uses: 4330
"\370\377\377\377" # Uses: 4375
"\000\000\000\372" # Uses: 4289
"\000\200" # Uses: 4133
"\002\232" # Uses: 3926
"\377\377\377\377\377\377\004z" # Uses: 3972
"\001\000\000\240" # Uses: 3831
"\001\000\001\010" # Uses: 3790
"\313\004\000\000\000\000\000\000" # Uses: 3745
"\001\000\000\000\000\000\0006" # Uses: 3835
"\002\253#\324b\226v\323\313o\267\243\337\220\351\224\2633\232\035" # Uses: 3857
"\037\000\000\000" # Uses: 3812
"C\000\000\000\000\000\000\000" # Uses: 3704
"U\346\003" # Uses: 3707
"Z\001\000\000\000\000\000\000" # Uses: 3687
"\377\377\377\371" # Uses: 3525
"\001\000\000\000\000\000\001\021" # Uses: 3502
"\001\000\000\000\000\000\002\253" # Uses: 3450
"\000\000\000\000\000\000\003\222" # Uses: 3374
"\026\000" # Uses: 3463
"\000\000\0073" # Uses: 3320
"\033\000\000\000" # Uses: 3343
"\377\377\377\003" # Uses: 3286
"\000\000\000\375" # Uses: 3264
"D\233\034[1\306\351\231\011fZ>I\303\367s\300$\031\012" # Uses: 2982
"\241\000\000\002" # Uses: 2766
"\001\000\000\000\000\000\002\256" # Uses: 2678
"VUUUUUU\001" # Uses: 2714
"\031\000\000\000" # Uses: 2556
"\000\000\000\005" # Uses: 2698
"\353\377\377\377" # Uses: 2613
"\317\375" # Uses: 2589
"\001\020" # Uses: 2554
"\376\320" # Uses: 2556
"\377\377\377\377\377\377\000\225" # Uses: 2530
"\001\000\375\320" # Uses: 2455
"\002\"" # Uses: 2432
"\377\377\377\377\377\377\377\001" # Uses: 2413
"\376\377\377\374" # Uses: 2422
"\001\000\000\027" # Uses: 2350
"\011\001" # Uses: 2442
"\274\014\000\000\000\000\000\000" # Uses: 2228
"\000\000\000\000\000\000\015\356" # Uses: 2267
"\001\000\000\000\000\000\000\004" # Uses: 2250
"\013\000" # Uses: 1983
"\000\000\000\000\000\000\002\307" # Uses: 1764
"\003\177" # Uses: 1816
"\001\000\000\000\000\000\000\"" # Uses: 1766
"\020\000" # Uses: 1870
"\010\001" # Uses: 1578
"\000\000\000\000\000\000\015\020" # Uses: 1620
"\376\377\377\372" # Uses: 1512
"\231\005\000\000\000\000\000\000" # Uses: 1506
"\000\000\000\020" # Uses: 1475
"G\012\000\000\000\000\000\000" # Uses: 1505
"\001\000\000\000\000\000\000b" # Uses: 1433
"\001\030" # Uses: 1305
"\000\000\000\004" # Uses: 1180
"\376\377\377\373" # Uses: 1135
"\036\000\000\000\000\000\000\000" # Uses: 1081
"\377\377\377\377\377\377\003\234" # Uses: 1064
"\347N\017\000\000\000\000\000" # Uses: 977
"\012\000" # Uses: 996
"\017\372\006\000\000\000\000\000" # Uses: 817
"\003\010" # Uses: 810
"\022\000" # Uses: 631
"U\035\236" # Uses: 493
"\377\377\377\377\377\377\003\235" # Uses: 459
"\243\000" # Uses: 315
"\375\377\377\377" # Uses: 283
"\017\000\000\000" # Uses: 266
"test in\001\000\000\000\000\000\000dte ca" # Uses: 252
"tesittn ermediate ca" # Uses: 266
"\001\255" # Uses: 232
###### End of recommended dictionary. ######
Done 19561223 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.JAUcBXyOap corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.wkel5SAeRt corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"U\035%" # Uses: 25862
"U\035\021" # Uses: 25854
"\237\000\000\000" # Uses: 25977
"\000\000\000\000\000\000\000V" # Uses: 25052
"\001\000\000\003" # Uses: 25846
"\200\000\000\001" # Uses: 25486
"!\000\000\020" # Uses: 25687
"\006\000\000\000\000\000\000\000" # Uses: 24818
".\000\000\000\000\000\000\000" # Uses: 25221
"\377\377\377\377\377\377\377>" # Uses: 24954
"\377\377\377\377\377\377\377\001" # Uses: 24830
"\010\000\000\200" # Uses: 25395
"\016\000\000\240" # Uses: 25653
"\024\000\000\000" # Uses: 25439
"U\000\000\000\000\000\000\000" # Uses: 24968
"\304\007\000\000\000\000\000\000" # Uses: 24995
"\370\377\377\377\377\377\377\177" # Uses: 24786
"\377\377\377\002" # Uses: 25850
"\201\000\000\000" # Uses: 25373
"+\006\001\004\001\2027\025\012" # Uses: 24868
"\000\000" # Uses: 25757
"U\035#" # Uses: 25514
"\000\000\000\000\000\000\003\216" # Uses: 24768
"\000\000\000\000\000\000\000*" # Uses: 24718
"\337\004" # Uses: 25714
"\005\000\000\000" # Uses: 25195
"\376\377\377\377\377\377\377\377" # Uses: 24325
"+\006\001" # Uses: 25648
"U\035\306" # Uses: 25508
"\250\035 " # Uses: 25683
"4\000\000\000\000\000\000\000" # Uses: 24738
"\000\200" # Uses: 25413
"\005Z" # Uses: 25303
"\377\030" # Uses: 25082
"\377\377" # Uses: 24962
" \000\000\020" # Uses: 24590
"\377\377\377\377\377\377\377\000" # Uses: 23834
"\177\000" # Uses: 24938
"\316\005" # Uses: 24879
"\325\035\017" # Uses: 24463
"\234\000" # Uses: 23337
"^\035#" # Uses: 23355
"U\035\011" # Uses: 23048
"\376\377\377\377\377\377\377\177" # Uses: 22148
"\000\000\000\000\000\000\000\007" # Uses: 22418
"\377\377\377\177" # Uses: 22449
"\001\000\000\000%\227\203\333" # Uses: 21705
"\177\377\377\377\377\377\377\370" # Uses: 21061
"\004\000\000\240" # Uses: 21614
"+\006\001\004\001\2027\025" # Uses: 20894
"\000\000\000\016" # Uses: 20802
"\377\377\377\377\377\377\000\200" # Uses: 20303
"\017\000\000 " # Uses: 20854
"M\006\000\000" # Uses: 19976
"U\035\341" # Uses: 19879
"+\006\001\005\005\007\001\001" # Uses: 15641
"\011\000\000\200" # Uses: 16117
"\\\035\021" # Uses: 16029
"\272\001" # Uses: 15301
"\240\000\000\000" # Uses: 14581
"L\000\000\000\000\000\000\000" # Uses: 14275
"+:\001" # Uses: 12124
"\377\377\377\005" # Uses: 11343
"\377\377\377\377\377\377\377\007" # Uses: 9952
"\373\377\377\377" # Uses: 8337
"\200\377\377\377\377\377\377\370" # Uses: 8290
"\001*" # Uses: 7847
"\377\377\377\377\377\377\377," # Uses: 6239
"\271\001\000\000\000\000\000\000" # Uses: 5493
"\240\000\000\005" # Uses: 5547
"\372\377\377\377" # Uses: 5406
"\014\000" # Uses: 4343
"\377\377\377\001" # Uses: 3611
"U\035\027" # Uses: 2140
"\312\003\000\000\000\000\000\000" # Uses: 1806
"\377\377\377\377\377\377\377\003" # Uses: 1421
"=\001\000\000\000\000\000\000" # Uses: 1348
"\000\000\000\000\000\000\000-" # Uses: 1007
###### End of recommended dictionary. ######
Done 39856697 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.wkel5SAeRt corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.d52kDhpquA corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"\317\375\000\000" # Uses: 29253
"\377\377\377\377" # Uses: 28872
"\200\000\000\000" # Uses: 28633
"\376\377" # Uses: 29141
"\200\000" # Uses: 29517
"Z\000" # Uses: 29043
"\001\000\375\320" # Uses: 28740
"\377\377\377\377\377\377\000\016" # Uses: 28800
"\001\000\000\000\000\000\000\000" # Uses: 28738
"\376\377\377\377\377\377\377\377" # Uses: 28640
"\000\000\000\000\000\000\000\005" # Uses: 28483
"\020\000\000\000" # Uses: 28820
"\001\000\000\000\000\000\000\002" # Uses: 28722
"\005\000\000\000\000\000\000\000" # Uses: 28648
"\377<" # Uses: 29088
"\365\033\000\000\000\000\000\000" # Uses: 28837
"\001\000\000\200" # Uses: 29061
"\377\377\377\377\377\377\000\004" # Uses: 28901
"\000\000\000y" # Uses: 29073
"\000\000\000\000\000\000\000\000" # Uses: 28557
"\001\000\000\000\000\000\000\001" # Uses: 28893
"\000\000\000\200" # Uses: 28993
"1\000\000\000\000\000\000\000" # Uses: 28725
"\000\000\000O" # Uses: 29043
"\024\000" # Uses: 28674
"\007\000\000\000" # Uses: 28941
"\001\000\000\000" # Uses: 28858
"\000\000" # Uses: 28705
"\001\000\000\000\000\000\000d" # Uses: 28161
"j\000\000\000" # Uses: 28643
"\015\000\000\000\000\000\000\000" # Uses: 28420
"\000\000\000H" # Uses: 28522
"\001\000\000R" # Uses: 28703
"\031\000\000\300" # Uses: 28628
"\013\000\000\000\000\000\000\000" # Uses: 28380
"o\000\000\000\000\000\000\000" # Uses: 28130
"\033\000\000\000\000\000\000\000" # Uses: 28368
"@\000\000\000\000\000\000\000" # Uses: 28148
"\200\000\000\002" # Uses: 28354
"\377\377\377\377\377\377\377N" # Uses: 28093
"\001\000\000p" # Uses: 28418
"\000\000\375\320" # Uses: 28421
"\003\000\000\000\000\000\000\000" # Uses: 28213
"\031\000\000@" # Uses: 28352
"\370\377\377\377\377\377\377\177" # Uses: 27911
"\003\000\000\300" # Uses: 27998
"\000\000\000+" # Uses: 28376
"\032\000" # Uses: 28531
"\023\000\000@" # Uses: 27646
"\001\000\000\000\000\000\000\004" # Uses: 27963
"\005\000\000\000" # Uses: 27810
"@\000\000\004" # Uses: 27418
"\377\377\000\000" # Uses: 27675
"\377\377\377\377\377\377\377\000" # Uses: 27131
"\376\377\377\377" # Uses: 27305
"\000\000\000\000\000\000\001x" # Uses: 27158
"\001\000\000\000\000\000\000z" # Uses: 26761
"\375\320" # Uses: 27014
"\377\377\377\377\377\377\377\006" # Uses: 26782
"\201\000\000\000" # Uses: 26624
"\374\320" # Uses: 26828
"\367=\004\000\000\000\000\000" # Uses: 26532
"\377\377\377\020" # Uses: 26204
"\377\377" # Uses: 26347
"\252\252\252\252\252\252\252\012" # Uses: 25302
"\206\001\000\000\000\000\000\000" # Uses: 24659
"\001\023" # Uses: 25059
"\376\320" # Uses: 23582
"\001\000\000\034" # Uses: 23691
"\377V" # Uses: 23091
"\000\000\000\000\000\000\000\014" # Uses: 22190
"\377\033" # Uses: 22342
"\000\000\000\000\000\000\001\267" # Uses: 20715
"\026\000\000\000" # Uses: 20743
"\000\000\000\000\000\000\0007" # Uses: 10829
"\377\377\377\377\377\377\377\002" # Uses: 9720
"?\000\000\015" # Uses: 8146
"\001\000\000\000\000\000\000~" # Uses: 1847
###### End of recommended dictionary. ######
Done 30246507 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.d52kDhpquA corpus/parse_name`
```

## parsed_certificate
command: cargo fuzz run -s none parsed_certificate /tmp/tmp.iB7RASyKhM corpus/parsed_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"U\035$" # Uses: 24521
"\015\000\000\000" # Uses: 24711
"\000\000\001\272" # Uses: 24516
"\000\000\000\002" # Uses: 24651
"\000\000\000\000\000\000\000%" # Uses: 24406
"\002\000\000\200" # Uses: 24399
"\000\000\000\200" # Uses: 24510
"\000\200" # Uses: 24505
"V\002\000\000\000\000\000\000" # Uses: 24383
"\377\377\377\377\377\377\377\003" # Uses: 24328
"\377\377\377\177" # Uses: 24427
"\037\000\000\200" # Uses: 24208
"\021\000\000 " # Uses: 24492
"\325\035%" # Uses: 24300
"\377\377\377\377\377\377\001\271" # Uses: 24273
"\000\000\000\000\000\000\001\275" # Uses: 23697
"\001\000\000\000\000\000\002x" # Uses: 24186
"j\004\000\000\000\000\000\000" # Uses: 24015
"\376\377\377\377\377\377\377\377" # Uses: 24250
"\004\273" # Uses: 24312
"2\035\036" # Uses: 23934
"\325\035\023" # Uses: 24070
"\027\003\000\000\000\000\000\000" # Uses: 23759
"\001\000\000\000\000\000\000\002" # Uses: 23971
"\003\000\000\000" # Uses: 23989
"\377\377\377\377\377\377\377\000" # Uses: 23886
"\012\000\000\000\000\000\000\000" # Uses: 23748
"\377\377\377\027" # Uses: 23455
"+\006\001" # Uses: 23431
"\027\000" # Uses: 23389
"\374\377\377\377" # Uses: 23580
"\003\000\000\000\000\000\000\000" # Uses: 23385
"\001\000\000\000\000\000\000\023" # Uses: 23200
"\377\377\377\377" # Uses: 23125
"\012\000" # Uses: 23295
"\002\000\000\000\000\000\000\000" # Uses: 23076
"\000\000\000\000\000\000\002\365" # Uses: 23101
"\020\000\000\000\000\000\000\000" # Uses: 22985
"\201\001\000\000\000\000\000\000" # Uses: 22747
"\377\003" # Uses: 22086
"\000\000\000\000\000\000\000w" # Uses: 22155
"\377\377\377\377\377\377\377\033" # Uses: 22090
"\377\377" # Uses: 21826
"\001\000\000\023" # Uses: 21096
"\002UUUUUUU" # Uses: 21333
"\375\377\000\000" # Uses: 21244
"\007\000\000\000" # Uses: 21377
"\000\000\000\000\000\000\000\037" # Uses: 20789
"\001\000\000\000\000\000\000\003" # Uses: 20600
"+\006U\035\021\005\001\001" # Uses: 19453
"\000\013" # Uses: 19273
"\201\000\000\010" # Uses: 18649
"*\203\010\214\234\036\001\002\002\001" # Uses: 18195
"\377\023" # Uses: 18331
"\200\000\000\003" # Uses: 16576
"\001\025" # Uses: 14720
"\363\377\377\377" # Uses: 14795
"\001\000\000\000\000\000\002V" # Uses: 13793
"\200\000\000\001" # Uses: 13792
"\201\000\000\017" # Uses: 14005
"\000\000\000\377" # Uses: 13485
"\377\377\377\377\377\377\000\024" # Uses: 13005
"\377\377\377\377\377\377\377\222" # Uses: 12729
"\000\012" # Uses: 12303
"!\000\000\020" # Uses: 10746
"\001\000\000\000\000\000\004z" # Uses: 10552
"\000\000\000\000\000\000\001\177" # Uses: 10707
"U\035\037" # Uses: 9859
"\006\377\377\377\377\377\377\377" # Uses: 9425
"\035U\036" # Uses: 9179
"\014\000\000\000\000\000\000\000" # Uses: 4013
"\001\000\000\000\000\000\000P" # Uses: 4036
"\001\000\000\000\000\000\000\001" # Uses: 3963
"\377\377\377\001" # Uses: 3918
"\000\000\000\373" # Uses: 3888
"\010\000\000\000\000\000\000\000" # Uses: 3851
"\200\000\000\000" # Uses: 3803
"TUUUUUU\005" # Uses: 1847
###### End of recommended dictionary. ######
Done 27133827 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parsed_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parsed_certificate/ -max_total_time=120 /tmp/tmp.iB7RASyKhM corpus/parsed_certificate`
```

