# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: fedb4cf5636dbf97f5091ac4efcd48dca745fac0
run: https://github.com/NDevTK/APIClient/actions/runs/50900785693 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 21
```
  Downloaded clap v4.6.1
  Downloaded getrandom v0.4.2
  Downloaded once_cell v1.21.4
  Downloaded serde_core v1.0.228
  Downloaded unicode-ident v1.0.24
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded camino v1.2.2
  Downloaded proc-macro2 v1.0.106
  Downloaded rayon-core v1.13.0
  Downloaded serde v1.0.228
  Downloaded indexmap v2.14.0
  Downloaded memchr v2.8.0
  Downloaded clap_builder v4.6.0
  Downloaded hashbrown v0.17.1
  Downloaded serde_json v1.0.150
  Downloaded winnow v1.0.3
  Downloaded rayon v1.12.0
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
   Compiling anstyle-parse v1.0.0
   Compiling crossbeam-epoch v0.9.18
   Compiling syn v2.0.117
   Compiling serde_json v1.0.150
   Compiling camino v1.2.2
   Compiling colorchoice v1.0.5
   Compiling thiserror v2.0.18
   Compiling getrandom v0.4.2
   Compiling rayon-core v1.13.0
   Compiling anstyle-query v1.1.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling rustix v1.1.4
   Compiling anstyle v1.0.14
   Compiling serde v1.0.228
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling memchr v2.8.0
   Compiling current_platform v0.2.0
   Compiling clap_lex v1.1.0
   Compiling cfg-if v1.0.4
   Compiling linux-raw-sys v0.12.1
   Compiling itoa v1.0.18
   Compiling heck v0.5.0
   Compiling bitflags v2.11.1
   Compiling strsim v0.11.1
   Compiling winnow v1.0.3
   Compiling anyhow v1.0.102
   Compiling clap_builder v4.6.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling serde_spanned v1.1.1
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling once_cell v1.21.4
   Compiling tempfile v3.27.0
   Compiling rayon v1.12.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 20.75s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.dpJjGE1JRu corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 221
```
"\377\377\377\001" # Uses: 238
"\020\000\000\000" # Uses: 210
"\377\377\377\377\377\377\007\313" # Uses: 217
"\000@" # Uses: 186
"\321\002" # Uses: 178
"\000\000\000\000\000\000\000 " # Uses: 224
"\007\000\000\000\000\000\000\000" # Uses: 197
"\022\000\000\000" # Uses: 202
"\000?\377\360" # Uses: 220
"\011\000" # Uses: 213
"\376\377\377\377\377\377\377\017" # Uses: 203
"\000\000\000\031" # Uses: 183
"\001\000\000\000\000\000\000\030" # Uses: 180
"\012\000" # Uses: 206
"\010\000\000\000" # Uses: 185
"\001\004" # Uses: 189
"9\004\000\000\000\000\000\000" # Uses: 211
"\346\327\022\275\333U\000\000" # Uses: 188
"\000\001" # Uses: 196
"\006\000\000\000\000\000\000\000" # Uses: 170
"\377\377\377\377\377\377\000F" # Uses: 183
"\377\377\377\377\377\377\377v" # Uses: 180
"\027\000" # Uses: 193
"2\004\000\000\000\000\000\000" # Uses: 167
">\001\000\000\000\000\000\000" # Uses: 162
"\377\000" # Uses: 165
"\000\002" # Uses: 180
"\000\000\000\000" # Uses: 172
"\000\001\000\000" # Uses: 160
"\037\377\377\377\377\377\377\377" # Uses: 166
"\377\377\377\377\377\377\377\027" # Uses: 167
"\000\000\001\255" # Uses: 158
"\000\010" # Uses: 200
"\212\000\000\000\000\000\000\000" # Uses: 140
"\006\000" # Uses: 159
"\001\000\000\000\000\000\000\013" # Uses: 134
"\001\000\000\000\000\000\000\004" # Uses: 157
"\035\375\377\000\000\000\000\000" # Uses: 124
"\001\017" # Uses: 131
"\001\000\000\004" # Uses: 143
"\000\007" # Uses: 140
"\001\000\000\000\000\000\000\011" # Uses: 122
"\000\000\000\000\000\000\000\002" # Uses: 128
"\341\377\377\377\377\377\377\377" # Uses: 138
"\016\377\377\377\377\377\377\377" # Uses: 111
"\001\010\034\362" # Uses: 112
"t\334\302\000" # Uses: 107
"\000\000\000\000\000\000\000\"" # Uses: 126
"\020\377\377\377\377\377\377\377" # Uses: 106
"\376\377\377\377\377\377\377\377" # Uses: 104
"\000\000\000\003" # Uses: 95
"\377\377\377\377\377\377\377\010" # Uses: 95
"\356\377\377\377" # Uses: 109
"\005\000\000\000" # Uses: 82
"\377\377\377\377\377\377\377\037" # Uses: 85
"\001\000\000\007" # Uses: 80
"\200\377\377\374" # Uses: 86
"\313\000\000\000\000\000\000\000" # Uses: 89
"\001\000\000\000\000\000\000\024" # Uses: 66
"\013\014\000\000\000\000\000\000" # Uses: 70
"\001\000\000\000\000\000\006\013" # Uses: 69
"\213\002\000\000\000\000\000\000" # Uses: 60
"\015\005\000\000" # Uses: 69
"\001\011" # Uses: 60
"7\004\000\000\000\000\000\000" # Uses: 57
"\022\000" # Uses: 55
"\001\000\000\000\000\000\000;" # Uses: 42
"\377\377\377\377\377\377\377\006" # Uses: 43
"\002\320" # Uses: 21
"\377\377\377\021" # Uses: 36
"\000\000\000\000\000\000\000\021" # Uses: 41
"\355\000\000\000" # Uses: 27
"\001\002" # Uses: 25
"\000\000\000\007" # Uses: 16
"V\000\000\000\000\000\000\000" # Uses: 10
"\001\000\000\000\000\000\000\007" # Uses: 4
"\001\000\000\000\000\000\006\354" # Uses: 3
"\000\010\000\000" # Uses: 2
###### End of recommended dictionary. ######
Done 432707 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.dpJjGE1JRu corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.YU8iUyzx3g corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 121
```
"\004\000\000\000" # Uses: 1570
"\377\004" # Uses: 1491
"\000\000\000\011" # Uses: 1539
"\020\000" # Uses: 1550
"\000\360\360\360\360\360\360\362" # Uses: 1522
"\022\000" # Uses: 1595
"\377\377\377\025" # Uses: 1462
"\376\377\377\377\377\377\377\377" # Uses: 1506
"U\035\023" # Uses: 1497
"\021\000\000 " # Uses: 1519
"\024\000\000\000" # Uses: 1484
"\004\000\000\000\000\000\000\000" # Uses: 1480
"\377\377\377\007" # Uses: 1541
"\377\005" # Uses: 1526
"\000\027" # Uses: 1485
"\000\000\000\000\000\000\000\220" # Uses: 1510
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \246\012>\247P\302\222fZ\332\333\342\220\257\222\276\255\237\206\014\333\022\214\374\210\005\234\245\013\273\273'" # Uses: 1353
"\377\377\377\005" # Uses: 1381
"\377\377\377\377\377\377\377?" # Uses: 1416
"\001\000\000\200" # Uses: 1350
"\377\377\377\377\377\377\377\033" # Uses: 1396
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 G\255#\231\341\232\301r\217\314\256\327\260\330\374PI\377\227\312\375\377\327\235F\314w\357\232\360\025i" # Uses: 1362
"\377\377\377\374" # Uses: 1330
"0\015\006\011*\206H\206\367\015\201\001\013\005\000" # Uses: 1354
"\001'" # Uses: 1419
"\004\000" # Uses: 1414
"\241\003\000\000\000\000\000\000" # Uses: 1390
"\377\377\377\377\377\377\377\003" # Uses: 1325
"\377\377\377\375" # Uses: 1293
"\377\377\377\372" # Uses: 1266
" \000\000\020" # Uses: 1301
"\000\000\000\351" # Uses: 1277
"\000\000\000\374" # Uses: 1290
"\377\000" # Uses: 1197
"\034\000\000\000\000\000\000\000" # Uses: 1276
"\000\000\000\012" # Uses: 1226
"\201\000" # Uses: 1129
"U;\037" # Uses: 1128
"\027\000" # Uses: 1068
"\000\004" # Uses: 975
"\011\000\000\000" # Uses: 971
"1\0150\013\006\003U\004\003\014\004root" # Uses: 942
"\000UUUUUUU" # Uses: 917
"\000\000\000\000\000\000\001\005" # Uses: 836
"U\350\016" # Uses: 825
"<\244\031\000\000\000\000\000" # Uses: 820
"&\000" # Uses: 857
"VUUUUUU\001" # Uses: 816
"\010\000" # Uses: 821
"\020\000\000@" # Uses: 827
"\035\000\000\000\000\000\000\000" # Uses: 795
"\025\001\000\000\000\000\000\000" # Uses: 817
"\021'\000\000\000\000\000\000" # Uses: 818
"\005\000\000\000" # Uses: 741
"\011\000" # Uses: 736
"U]\023" # Uses: 679
"\001\026" # Uses: 692
"3\000\000\000\000\000\000\000" # Uses: 670
"\017\000" # Uses: 595
"\000\005" # Uses: 628
"Q\346\000\000\000\000\000\000" # Uses: 558
"*\000\000\000" # Uses: 531
"\377\377\377\364" # Uses: 544
"\015\000\000\000" # Uses: 598
"\0120" # Uses: 524
"\377\377\377\377\377\377\002\251" # Uses: 480
"\001\000\000\000\000\000\000\015" # Uses: 449
"0\015\346\007\000\000\000\000\000\000\001\001\013\005\000" # Uses: 436
"Uz\016" # Uses: 363
"\004x" # Uses: 398
"\001\027" # Uses: 243
"\000\000\000\000\000\000\010)" # Uses: 227
"\377\011" # Uses: 170
"\027\000\000\000" # Uses: 142
"\017\000\000\000\000\000\000\000" # Uses: 152
"\014\016\000\000\000\000\000\000" # Uses: 96
"\024\001\000\000\000\000\000\000" # Uses: 60
"(\000" # Uses: 48
###### End of recommended dictionary. ######
Done 3545329 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.YU8iUyzx3g corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.jF4xvYJdGO corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 121
```
#37212605	REDUCE cov: 456 ft: 887 corp: 234/9580b lim: 4096 exec/s: 459414 rss: 42Mb L: 78/133 MS: 1 EraseBytes-
#37445528	REDUCE cov: 456 ft: 887 corp: 234/9579b lim: 4096 exec/s: 462290 rss: 42Mb L: 54/133 MS: 3 ChangeByte-EraseBytes-ChangeBit-
#37451059	REDUCE cov: 456 ft: 887 corp: 234/9574b lim: 4096 exec/s: 462358 rss: 42Mb L: 73/133 MS: 1 EraseBytes-
#37497739	REDUCE cov: 456 ft: 887 corp: 234/9573b lim: 4096 exec/s: 462935 rss: 42Mb L: 23/133 MS: 5 PersAutoDict-EraseBytes-InsertByte-EraseBytes-CrossOver- DE: "\027\000\000\340"-
#38091910	NEW    cov: 456 ft: 888 corp: 235/9668b lim: 4096 exec/s: 458938 rss: 42Mb L: 95/133 MS: 1 CMP- DE: "\024\000"-
#38815062	REDUCE cov: 456 ft: 888 corp: 235/9665b lim: 4096 exec/s: 462084 rss: 42Mb L: 5/133 MS: 2 CMP-EraseBytes- DE: "*\003"-
#39986989	REDUCE cov: 456 ft: 888 corp: 235/9663b lim: 4096 exec/s: 459620 rss: 42Mb L: 9/133 MS: 2 ChangeBinInt-EraseBytes-
#40205501	REDUCE cov: 456 ft: 888 corp: 235/9661b lim: 4096 exec/s: 462132 rss: 42Mb L: 3/133 MS: 2 EraseBytes-ShuffleBytes-
#41585323	REDUCE cov: 456 ft: 888 corp: 235/9660b lim: 4096 exec/s: 462059 rss: 42Mb L: 95/133 MS: 2 CMP-EraseBytes- DE: "\017\000\000 "-
#43746196	REDUCE cov: 456 ft: 888 corp: 235/9652b lim: 4096 exec/s: 460486 rss: 42Mb L: 26/133 MS: 3 EraseBytes-CopyPart-ChangeBinInt-
#44297193	REDUCE cov: 456 ft: 888 corp: 235/9651b lim: 4096 exec/s: 461429 rss: 42Mb L: 25/133 MS: 2 PersAutoDict-EraseBytes- DE: "*\003"-
#45905567	REDUCE cov: 456 ft: 888 corp: 235/9650b lim: 4096 exec/s: 459055 rss: 42Mb L: 5/133 MS: 4 CrossOver-ChangeByte-ChangeByte-EraseBytes-
#48385675	REDUCE cov: 456 ft: 888 corp: 235/9647b lim: 4096 exec/s: 460815 rss: 42Mb L: 22/133 MS: 3 ChangeByte-EraseBytes-ChangeBinInt-
#48994437	REDUCE cov: 456 ft: 888 corp: 235/9646b lim: 4096 exec/s: 462211 rss: 42Mb L: 21/133 MS: 2 CopyPart-EraseBytes-
#48995129	REDUCE cov: 456 ft: 888 corp: 235/9645b lim: 4096 exec/s: 462218 rss: 42Mb L: 20/133 MS: 2 EraseBytes-CopyPart-
#49758152	REDUCE cov: 456 ft: 888 corp: 235/9643b lim: 4096 exec/s: 460723 rss: 42Mb L: 9/133 MS: 3 EraseBytes-ChangeASCIIInt-CopyPart-
#51595250	REDUCE cov: 456 ft: 888 corp: 235/9629b lim: 4096 exec/s: 460671 rss: 42Mb L: 40/133 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\377\003"-
#53517538	REDUCE cov: 456 ft: 888 corp: 235/9619b lim: 4096 exec/s: 461358 rss: 42Mb L: 13/133 MS: 3 EraseBytes-ChangeBinInt-ChangeBinInt-
#53615421	REDUCE cov: 456 ft: 888 corp: 235/9618b lim: 4096 exec/s: 462201 rss: 42Mb L: 7/133 MS: 3 ChangeBinInt-InsertByte-EraseBytes-
#55694686	DONE   cov: 456 ft: 888 corp: 235/9618b lim: 4096 exec/s: 460286 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 86302
"\027\000\000\340" # Uses: 91494
"*\303" # Uses: 92624
"\002\000" # Uses: 93048
"\001\000\000\000" # Uses: 91618
"\001\000\000\000\000\000\000\000" # Uses: 86164
"\020\000\000\000\000\000\000\000" # Uses: 86535
"\377\012" # Uses: 92628
"\004\000\000@" # Uses: 91715
"?\000\0003" # Uses: 91691
"0\004" # Uses: 92820
"\000\000\000\000\000\000\000\004" # Uses: 87032
"\377\377\377\377" # Uses: 91465
"(\003" # Uses: 91860
"\013\000" # Uses: 92963
"\001\000" # Uses: 93018
"*\004" # Uses: 92668
"\014\000\000\000\000\000\000\000" # Uses: 86781
"\377\377\377\377\377\377\377@" # Uses: 86251
"\001\000\000\006" # Uses: 91541
"*\003" # Uses: 92259
"*\000" # Uses: 92787
"\003\000" # Uses: 92805
"\377\377\377\377\377\377\377\\" # Uses: 86603
"\000\000\000\000" # Uses: 91703
"\005\000\000\000" # Uses: 91625
".\004" # Uses: 92640
"\000\000\000\000\000\000\000\025" # Uses: 86378
"\377\003" # Uses: 91882
"\200\000\000\035" # Uses: 91002
"\200\000" # Uses: 92681
"*\333" # Uses: 92775
"*[" # Uses: 91905
"\377\377\377\026" # Uses: 91116
"\213\004" # Uses: 92611
"\003\000\000\000" # Uses: 91442
"\015\000\000\000\000\000\000\000" # Uses: 85270
"\024\000" # Uses: 92644
"\035\000\000@" # Uses: 91235
"\004\000" # Uses: 92401
"\037\000\000\035" # Uses: 91519
"\000\000\000\006" # Uses: 91608
"\000?" # Uses: 91200
"\000\000\000\000\000\000\000\225" # Uses: 85468
"\204\000\000\000\000\000\000\000" # Uses: 84457
"\003\035" # Uses: 83896
"*5" # Uses: 82078
"\000\000" # Uses: 76527
"0\003" # Uses: 73742
"\006\000\000 " # Uses: 72891
"\376\377" # Uses: 73519
"\000\000\000\000\000\000\000\216" # Uses: 63383
"E\003" # Uses: 49154
"\037\000\000\020" # Uses: 47837
"\005\000\000\000\000\000\000\000" # Uses: 44467
"\005\000" # Uses: 32184
"\017\000\000 " # Uses: 21642
###### End of recommended dictionary. ######
Done 55694686 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.jF4xvYJdGO corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.3uYFB2DSYJ corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"\200\000" # Uses: 5616
"\000\020" # Uses: 5648
"\020\000\000 " # Uses: 5722
"\001\252\252\252\252\252\252\252" # Uses: 5608
"\177\000" # Uses: 5734
"\034\000\000\000\000\000\000\000" # Uses: 5564
"\377\377\377\377\377\377\377\000" # Uses: 5528
"\001\000\000\000\000\000\000\004" # Uses: 5694
"\274\001\000\000" # Uses: 5676
"\000\201" # Uses: 5528
"\016\000\000\000\000\000\000\000" # Uses: 5632
"U\035\021" # Uses: 5616
"\377\377\377\010" # Uses: 5556
"\377\377\377\377\377\377\377\022" # Uses: 5506
"\377\377\377\377\377\377\377x" # Uses: 5554
"\037\000\000\000\000\000\000\000" # Uses: 5647
"U\035\370" # Uses: 5680
"\377\377" # Uses: 5490
"\025\000\000\000\000\000\000\000" # Uses: 5417
"\027\000\000\000" # Uses: 5423
"\001\003" # Uses: 5618
"#\000\000\000\000\000\000\000" # Uses: 5408
"\001\000\000\000\000\000\000\001" # Uses: 5434
"\001\000\000\000\000\000\000\002" # Uses: 5596
"\000\000\000\000" # Uses: 5414
"\003\000\000\000\000\000\000\000" # Uses: 5375
"1\0350\033\006\003U\004\003\014\024tes; intermediate ca" # Uses: 5205
"\200\000\000\000" # Uses: 5291
"U\035%" # Uses: 5253
"\032\000\000\000" # Uses: 5289
"\007\000" # Uses: 5253
"\003\000\000\000" # Uses: 5240
"U\035\037" # Uses: 5316
"\000\000\000\200" # Uses: 5045
"\276\001" # Uses: 5111
"\377\377\377\377\377\377\377\012" # Uses: 5112
"\001\000\000\000\000\000\002\207" # Uses: 4956
"\376\377\377\326" # Uses: 5114
"\000\000\000\000\000\000\000\013" # Uses: 5009
"\377\377\377\007" # Uses: 5015
"\001\030" # Uses: 5044
"\222\000\000\000\000\000\000\000" # Uses: 4994
"\377\377\377\002" # Uses: 5097
"\001\024" # Uses: 4956
"A\035\037" # Uses: 4941
"\020\377\377\377\377\377\377\377" # Uses: 4974
"\000\000\000\000\000\000\000\351" # Uses: 4874
"\001\201" # Uses: 4609
"\000\000\000\000\000\000\000\016" # Uses: 4658
"\023\001\000\000\000\000\000\000" # Uses: 4611
"\201\000\000\000" # Uses: 4714
"\247\002" # Uses: 4570
"\001\316" # Uses: 4597
"\000\000\375\320" # Uses: 4521
"\377\377\377\356" # Uses: 4503
"\001\000\000\000\000\000\000\223" # Uses: 4487
"\200\000\000\012" # Uses: 4290
"@\000\000\026" # Uses: 4396
"A\000\000\010" # Uses: 4235
"\377\377\374\320" # Uses: 4348
"\240k\000\000\000\000\000\000" # Uses: 4256
"\000\000\001\352" # Uses: 4131
"\026\000\000\000" # Uses: 4158
"http://example.com/f=o.crl" # Uses: 4091
"\000\000\000\360" # Uses: 3914
"\341\000\000\030" # Uses: 3918
"\001\000" # Uses: 3888
"\001\200" # Uses: 3786
"*\344\004" # Uses: 3596
"\020\000" # Uses: 3671
"\001\020" # Uses: 3397
"\037\000\000`" # Uses: 3236
"\376\377\377\232" # Uses: 3096
"\377\377\377\020" # Uses: 2813
"\376\377\377\377" # Uses: 2705
"\377\017" # Uses: 903
"\377\377\377\377\377\377\377\001" # Uses: 762
"\001UUUUUUU" # Uses: 36
###### End of recommended dictionary. ######
Done 9434162 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.3uYFB2DSYJ corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.8Ld04DWAYu corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\365" # Uses: 5837
"\357U\022\204qR2\336\222\342F\303#2\223b\2612I;\261kX\236GuR\013\353\207\032V" # Uses: 5868
"\377\002" # Uses: 5921
"Bl@ockedSPK" # Uses: 5769
"\000\000\000\000\000\000\000\303" # Uses: 5622
"l\000\000\000\000\000\000\000" # Uses: 5830
"\000\014" # Uses: 5661
"\001\000\000\000\000\000\000\034" # Uses: 5621
"NumParents" # Uses: 5928
"\001\000\000\000\000\000\000\211" # Uses: 5333
"\004\000\000\000" # Uses: 5334
"\370\006\303\220\357\215\021e\357a\274w\357f\336K$Z1\365\276\277\020)\003\217\363\034P\246?Y" # Uses: 5153
"\021\000" # Uses: 5212
"\005\000" # Uses: 5155
"p\322\004\000\000\000\000\000" # Uses: 5103
"V\000" # Uses: 4952
"K\000\000\000" # Uses: 4913
"APZW1I" # Uses: 4770
"\006\000\000\000\000\000\000\000" # Uses: 4689
"\000\000\000\022" # Uses: 4637
"ContentType" # Uses: 4698
"BlockgdSPKIs" # Uses: 4763
"Bcked" # Uses: 4766
"\377\377\377\377\377\377\377\037" # Uses: 4636
"Limited" # Uses: 4553
"\001\020" # Uses: 4477
"\307\377\377\377" # Uses: 4584
"\033\000\000\000\000\000\000\000" # Uses: 4318
"\000\000\000\034" # Uses: 4226
"\377\377\377\377\377\377\000\022" # Uses: 4310
"\000\000\000\370" # Uses: 4075
"\377\377\377\377\377\377\377E" # Uses: 4139
"\211(\305\223\230\260\361q\300\371o\332\346\253\215\320\364\216\340m\027M\241\014@J\300\001C\307\247I" # Uses: 4112
"\377\377\377\376" # Uses: 3967
"NumParent" # Uses: 4123
"\000\000\000\000\000\000\000\277" # Uses: 3943
"\000\000\000\000\024\226\024\014" # Uses: 3882
"\000\000\000\016" # Uses: 3799
"\000\004" # Uses: 3756
"f\000\000\000\000\000\000\000" # Uses: 3684
"\003\000" # Uses: 3637
"\001\000\000\006" # Uses: 3698
"\370\377\377\377" # Uses: 3622
"\030\004\000\000\000\000\000\000" # Uses: 3498
"\377\377\377\377\377\377\377M" # Uses: 3436
"\001\013" # Uses: 3293
"\376\377\377\372" # Uses: 3486
"\001\002" # Uses: 3348
"\001\000\000\000\000\000\0005" # Uses: 3323
"\001\000\000\000\000\000\000\325" # Uses: 3211
"\377\021" # Uses: 3148
"\000\000\000\000\000\000\000<" # Uses: 2926
"\002\251_CC\020\031\351\334\"_\005\364\0313\001\220\336\264\243\361\206\234\252\311\204+@=\313\356w" # Uses: 2779
"\356\377\377\377" # Uses: 2830
"LimitedS" # Uses: 2760
"DeltaFrom" # Uses: 2828
"ContentTy" # Uses: 2779
"\367\377\377\377" # Uses: 2639
"\377\017" # Uses: 2615
"DeltaFro" # Uses: 2588
"\013\000" # Uses: 2534
"\377\000" # Uses: 2441
"\006\000\000\000" # Uses: 2380
"\034\000\000\000\000\000\000\000" # Uses: 2326
"\025\000" # Uses: 2286
"\355\377\377\377" # Uses: 2359
"\377\377\377\377\377\377\377\310" # Uses: 1956
"\377\377\377\377\377\377\377\014" # Uses: 1992
"\377\377\377\377\377\377\377A" # Uses: 1772
"\353\000\000\000\000\000\000\000" # Uses: 1405
"\015\000\000\000" # Uses: 1396
"equence" # Uses: 1367
"\377H" # Uses: 1265
"\031\000\000\000\000\000\000\000" # Uses: 1198
"BlockedSP" # Uses: 840
"VersioJJ" # Uses: 892
"I\000\000\000\000\000\000\000" # Uses: 834
"\377\377\377\377\377\377\377\033" # Uses: 711
###### End of recommended dictionary. ######
Done 15914486 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.8Ld04DWAYu corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.carCWHJ3gP corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\177\000" # Uses: 2830
"\377\377\000\020" # Uses: 2778
"\000\000\000\000\000\000\000 " # Uses: 2794
"\001\000\000\000\000\000\000\002" # Uses: 2755
"\001\000\000 " # Uses: 2711
"\000\000\000\000\000\000\000\013" # Uses: 2645
"\012\000\000\000" # Uses: 2649
"4\000\000\000\000\000\000\000" # Uses: 2666
"\377\377\377\377\377\377\377 " # Uses: 2475
"\213\001\000\000\000\000\000\000" # Uses: 2530
"\001\000\000\000\000\000\000X" # Uses: 2525
"tZ" # Uses: 2507
"\375\377" # Uses: 2508
"\377\377\377\177" # Uses: 2446
"\001\000\001\000" # Uses: 2479
"\377\377\376\376" # Uses: 2330
"\377\377\377\377\377\377\377G" # Uses: 2393
"\003\000\000\000\000\000\000\000" # Uses: 2230
"\001\000\000\000\000\000\0003" # Uses: 2339
"\012\000" # Uses: 2344
"\377\377\377\377\377\377\377\007" # Uses: 2286
"@\000\000\000\000\000\000\000" # Uses: 2290
"\317\375" # Uses: 2351
"\374\360" # Uses: 2236
"\377\035\000\000" # Uses: 2176
"\201\000" # Uses: 2270
"\375\377\000\000" # Uses: 2098
"\000\00016" # Uses: 2140
"\376\320" # Uses: 2071
"\377\377\377\377\377\377\377\015" # Uses: 2030
"\377\377\377\377\377\377\377\002" # Uses: 1955
"\000\200" # Uses: 2066
"\016\000" # Uses: 2037
"\037\021" # Uses: 2026
"\002\000\000\000\000\000\000\000" # Uses: 1958
"\377\37706" # Uses: 1980
"c\000\000\000\000\000\000\000" # Uses: 1943
"\000\0000\305" # Uses: 2005
"\321\375\000\000" # Uses: 1991
"|\000\000\000\000\000\000\000" # Uses: 1922
"&\004" # Uses: 1878
"\377\012" # Uses: 1834
"\200\000" # Uses: 1772
")0\000\000" # Uses: 1854
"\300\037\377\253" # Uses: 1785
"\376\004" # Uses: 1758
"\000\002" # Uses: 1738
"\301\000?\257" # Uses: 1617
"\000\000\000\000\000\000\000\002" # Uses: 1602
"\374\320" # Uses: 1550
"YZ" # Uses: 1585
"\000\020" # Uses: 1426
"&\000\000\000\000\000\000\000" # Uses: 1509
"\001\000\000\000\000\000\000\012" # Uses: 1447
"\013 " # Uses: 1384
"19\000\000" # Uses: 1311
"\377\377\377\377\377\377\377?" # Uses: 1227
"\317\375\000\000" # Uses: 1233
"\000\000\000\000\000\000\000\020" # Uses: 1191
"=t\016\000\000\000\000\000" # Uses: 1117
"\021\000" # Uses: 1013
"\001\000\000\000\000\000\000@" # Uses: 1004
"\201\000\000\000" # Uses: 961
"\0020" # Uses: 892
"11" # Uses: 808
"\321\375" # Uses: 750
"\377\377\377\377\377\377\377\017" # Uses: 697
"\000\000\000\000\000\000\000\021" # Uses: 592
"\010\000\000\000\000\000\000\000" # Uses: 615
"\002\000\000\000" # Uses: 573
"\001\000\000\000\000\000\000\003" # Uses: 430
"\327\330\331'" # Uses: 454
"Z9" # Uses: 363
"\222\000\000\000\000\000\000\000" # Uses: 248
"\006\000\000\000\000\000\000\000" # Uses: 146
"\025\000\000\000\000\000\000\000" # Uses: 124
"\031\000\000@" # Uses: 93
"\000\000\000\000\000\000\001\212" # Uses: 14
###### End of recommended dictionary. ######
Done 4373275 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.carCWHJ3gP corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.iF0dNN6xLp corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 113
```
#2027589	REDUCE cov: 2133 ft: 14092 corp: 3420/474Kb lim: 801 exec/s: 18432 rss: 42Mb L: 44/784 MS: 1 EraseBytes-
#2027817	REDUCE cov: 2133 ft: 14092 corp: 3420/474Kb lim: 801 exec/s: 18434 rss: 42Mb L: 79/784 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#2027953	REDUCE cov: 2133 ft: 14092 corp: 3420/474Kb lim: 801 exec/s: 18435 rss: 42Mb L: 55/784 MS: 1 EraseBytes-
#2028042	REDUCE cov: 2133 ft: 14093 corp: 3421/474Kb lim: 801 exec/s: 18436 rss: 42Mb L: 171/784 MS: 4 ChangeBinInt-InsertByte-ChangeBinInt-PersAutoDict- DE: "12e"-
#2028158	NEW    cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18437 rss: 42Mb L: 788/788 MS: 1 CopyPart-
#2028266	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18438 rss: 42Mb L: 33/788 MS: 3 ChangeASCIIInt-ChangeBinInt-EraseBytes-
#2028273	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18438 rss: 42Mb L: 101/788 MS: 2 ChangeBit-EraseBytes-
#2028491	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18440 rss: 42Mb L: 138/788 MS: 3 ShuffleBytes-InsertByte-EraseBytes-
#2028817	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18443 rss: 42Mb L: 20/788 MS: 1 EraseBytes-
#2029079	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18446 rss: 42Mb L: 52/788 MS: 2 CMP-EraseBytes- DE: "1.0.0.5"-
#2029260	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18447 rss: 42Mb L: 20/788 MS: 1 EraseBytes-
#2029861	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18453 rss: 42Mb L: 38/788 MS: 1 EraseBytes-
#2030147	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18455 rss: 42Mb L: 76/788 MS: 1 EraseBytes-
#2030233	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18290 rss: 42Mb L: 38/788 MS: 1 EraseBytes-
#2030289	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18290 rss: 42Mb L: 228/788 MS: 1 EraseBytes-
#2030379	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18291 rss: 42Mb L: 713/788 MS: 5 ChangeByte-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-CopyPart-
#2031040	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18297 rss: 42Mb L: 23/788 MS: 1 EraseBytes-
#2031277	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18299 rss: 42Mb L: 210/788 MS: 2 InsertByte-EraseBytes-
#2031453	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18301 rss: 42Mb L: 17/788 MS: 1 EraseBytes-
#2031600	REDUCE cov: 2133 ft: 14098 corp: 3422/475Kb lim: 801 exec/s: 18302 rss: 42Mb L: 144/788 MS: 2 ChangeASCIIInt-EraseBytes-
#2031628	NEW    cov: 2133 ft: 14102 corp: 3423/475Kb lim: 801 exec/s: 18302 rss: 42Mb L: 616/788 MS: 3 ShuffleBytes-CrossOver-CrossOver-
#2031983	REDUCE cov: 2133 ft: 14102 corp: 3423/475Kb lim: 801 exec/s: 18306 rss: 42Mb L: 92/788 MS: 5 InsertByte-CopyPart-ChangeASCIIInt-ChangeBinInt-EraseBytes-
#2031998	NEW    cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18306 rss: 42Mb L: 579/788 MS: 5 ChangeByte-InsertByte-CopyPart-InsertByte-CopyPart-
#2032057	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18306 rss: 42Mb L: 57/788 MS: 4 InsertRepeatedBytes-InsertByte-ShuffleBytes-EraseBytes-
#2032228	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18308 rss: 42Mb L: 203/788 MS: 1 EraseBytes-
#2032244	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18308 rss: 42Mb L: 149/788 MS: 1 EraseBytes-
#2033048	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18315 rss: 42Mb L: 34/788 MS: 4 InsertByte-ChangeBit-ChangeASCIIInt-EraseBytes-
#2033109	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18316 rss: 42Mb L: 19/788 MS: 1 EraseBytes-
#2033115	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18316 rss: 42Mb L: 34/788 MS: 1 EraseBytes-
#2033396	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18318 rss: 42Mb L: 138/788 MS: 1 EraseBytes-
#2033469	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18319 rss: 42Mb L: 90/788 MS: 3 CMP-ChangeASCIIInt-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#2033636	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18321 rss: 42Mb L: 22/788 MS: 2 CrossOver-EraseBytes-
#2034082	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18325 rss: 42Mb L: 98/788 MS: 1 EraseBytes-
#2034508	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18328 rss: 42Mb L: 360/788 MS: 1 EraseBytes-
#2034584	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18329 rss: 42Mb L: 28/788 MS: 1 EraseBytes-
#2035000	REDUCE cov: 2133 ft: 14105 corp: 3424/476Kb lim: 801 exec/s: 18333 rss: 42Mb L: 175/788 MS: 1 EraseBytes-
#2035480	REDUCE cov: 2133 ft: 14107 corp: 3425/476Kb lim: 801 exec/s: 18337 rss: 42Mb L: 627/788 MS: 5 CrossOver-CopyPart-ChangeBit-ChangeByte-CopyPart-
#2035623	REDUCE cov: 2133 ft: 14107 corp: 3425/476Kb lim: 801 exec/s: 18338 rss: 42Mb L: 242/788 MS: 3 ShuffleBytes-CopyPart-EraseBytes-
#2035895	REDUCE cov: 2133 ft: 14107 corp: 3425/476Kb lim: 801 exec/s: 18341 rss: 42Mb L: 19/788 MS: 2 ChangeByte-EraseBytes-
#2036187	REDUCE cov: 2133 ft: 14107 corp: 3425/476Kb lim: 801 exec/s: 18344 rss: 42Mb L: 326/788 MS: 2 ShuffleBytes-EraseBytes-
#2036249	NEW    cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18344 rss: 42Mb L: 638/788 MS: 2 ChangeASCIIInt-ChangeASCIIInt-
#2036475	REDUCE cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18346 rss: 42Mb L: 29/788 MS: 1 EraseBytes-
#2036478	REDUCE cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18346 rss: 42Mb L: 127/788 MS: 3 EraseBytes-ShuffleBytes-CopyPart-
#2036585	REDUCE cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18347 rss: 42Mb L: 294/788 MS: 2 EraseBytes-ChangeBit-
#2037207	REDUCE cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18353 rss: 42Mb L: 52/788 MS: 2 InsertByte-EraseBytes-
#2037624	REDUCE cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18356 rss: 42Mb L: 93/788 MS: 2 CrossOver-EraseBytes-
#2037716	REDUCE cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18357 rss: 42Mb L: 274/788 MS: 2 ChangeBinInt-EraseBytes-
#2037927	NEW    cov: 2133 ft: 14112 corp: 3427/477Kb lim: 801 exec/s: 18359 rss: 42Mb L: 58/788 MS: 1 CopyPart-

thread '<unnamed>' (5278) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5278== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 4 CopyPart-ChangeBit-ChangeBit-CopyPart-; base unit: 7526e943adae11ebd8427864d041d8bba90cad11
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-a230f733eefdf2a8b9eae1778ca1921ede889182

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-a230f733eefdf2a8b9eae1778ca1921ede889182

Output of `std::fmt::Debug`:

	[49, 46, 48, 44, 48, 46, 53, 32, 102, 195, 179, 195, 179, 46, 120, 110, 45, 45, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 46, 53, 32, 102, 195, 179, 195, 179, 46, 120, 110, 45, 45, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 99, 59, 111, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 95, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 111, 45, 75, 103, 110, 101, 115, 99, 59, 111, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 95, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 111, 45, 75, 103, 110, 101, 115, 99, 59, 111, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 95, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 111, 45, 75, 103, 110, 101, 115, 116, 116, 97, 10, 48, 49, 32, 50, 1, 0, 0, 109, 97, 99, 104, 97, 109, 112, 108, 179, 46, 116, 101, 91, 116, 10]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-a230f733eefdf2a8b9eae1778ca1921ede889182

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-a230f733eefdf2a8b9eae1778ca1921ede889182

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.iF0dNN6xLp corpus/dns_hosts_parse`
```
reasons:
```
16880-#2037716	REDUCE cov: 2133 ft: 14110 corp: 3426/477Kb lim: 801 exec/s: 18357 rss: 42Mb L: 274/788 MS: 2 ChangeBinInt-EraseBytes-
16881-#2037927	NEW    cov: 2133 ft: 14112 corp: 3427/477Kb lim: 801 exec/s: 18359 rss: 42Mb L: 58/788 MS: 1 CopyPart-
16882-
16883:thread '<unnamed>' (5278) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
16884-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
16885-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
16886-==5278== ERROR: libFuzzer: deadly signal
16887-NOTE: libFuzzer has rudimentary signal handlers.
16888-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
16889-SUMMARY: libFuzzer: deadly signal
16890-MS: 4 CopyPart-ChangeBit-ChangeBit-CopyPart-; base unit: 7526e943adae11ebd8427864d041d8bba90cad11
16891-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-a230f733eefdf2a8b9eae1778ca1921ede889182
16892-
16893-────────────────────────────────────────────────────────────────────────────────
16894-
16895-Failing input:
16896-
16897-	artifacts/dns_hosts_parse/crash-a230f733eefdf2a8b9eae1778ca1921ede889182
16898-
16899-Output of `std::fmt::Debug`:
16900-
16901-	[49, 46, 48, 44, 48, 46, 53, 32, 102, 195, 179, 195, 179, 46, 120, 110, 45, 45, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 46, 53, 32, 102, 195, 179, 195, 179, 46, 120, 110, 45, 45, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 99, 59, 111, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 95, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 111, 45, 75, 103, 110, 101, 115, 99, 59, 111, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 95, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 111, 45, 75, 103, 110, 101, 115, 99, 59, 111, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 95, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 63, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 111, 45, 75, 103, 110, 101, 115, 116, 116, 97, 10, 48, 49, 32, 50, 1, 0, 0, 109, 97, 99, 104, 97, 109, 112, 108, 179, 46, 116, 101, 91, 116, 10]
16902-
16903-Reproduce with:
16904-
16905-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-a230f733eefdf2a8b9eae1778ca1921ede889182
16906-
16907-Minimize test case with:
16908-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.Toh3FQnncq corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 122
```
#316836	REDUCE cov: 44 ft: 64 corp: 23/505b lim: 3068 exec/s: 0 rss: 42Mb L: 22/110 MS: 2 EraseBytes-CrossOver-
#333961	REDUCE cov: 44 ft: 64 corp: 23/504b lim: 3233 exec/s: 0 rss: 42Mb L: 60/110 MS: 5 CopyPart-InsertByte-CopyPart-EraseBytes-InsertByte-
#437788	REDUCE cov: 44 ft: 64 corp: 23/500b lim: 4096 exec/s: 0 rss: 42Mb L: 55/110 MS: 2 CrossOver-EraseBytes-
#500900	REDUCE cov: 44 ft: 64 corp: 23/495b lim: 4096 exec/s: 0 rss: 42Mb L: 19/110 MS: 2 EraseBytes-CopyPart-
#555528	REDUCE cov: 44 ft: 64 corp: 23/493b lim: 4096 exec/s: 0 rss: 42Mb L: 53/110 MS: 3 CopyPart-CrossOver-EraseBytes-
#556794	REDUCE cov: 44 ft: 64 corp: 23/491b lim: 4096 exec/s: 0 rss: 42Mb L: 51/110 MS: 1 EraseBytes-
#577087	REDUCE cov: 44 ft: 64 corp: 23/490b lim: 4096 exec/s: 0 rss: 42Mb L: 50/110 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#590589	REDUCE cov: 44 ft: 64 corp: 23/489b lim: 4096 exec/s: 0 rss: 42Mb L: 49/110 MS: 2 CopyPart-EraseBytes-
#604813	REDUCE cov: 44 ft: 64 corp: 23/488b lim: 4096 exec/s: 0 rss: 42Mb L: 48/110 MS: 4 InsertByte-CrossOver-ShuffleBytes-EraseBytes-
#667005	REDUCE cov: 44 ft: 64 corp: 23/486b lim: 4096 exec/s: 0 rss: 42Mb L: 31/110 MS: 2 ChangeBinInt-EraseBytes-
#667058	REDUCE cov: 44 ft: 64 corp: 23/485b lim: 4096 exec/s: 0 rss: 42Mb L: 109/109 MS: 3 ChangeBinInt-EraseBytes-PersAutoDict- DE: "\000\000"-
#672560	REDUCE cov: 44 ft: 64 corp: 23/482b lim: 4096 exec/s: 0 rss: 42Mb L: 45/109 MS: 2 CopyPart-EraseBytes-
#678435	REDUCE cov: 44 ft: 64 corp: 23/478b lim: 4096 exec/s: 0 rss: 42Mb L: 41/109 MS: 5 PersAutoDict-ChangeBit-CMP-ChangeByte-EraseBytes- DE: "\377\377"-"\001\000"-
#679644	REDUCE cov: 44 ft: 64 corp: 23/477b lim: 4096 exec/s: 0 rss: 42Mb L: 26/109 MS: 4 ChangeByte-EraseBytes-PersAutoDict-CrossOver- DE: "\377\377\377\377\377\377\377\377"-
#683438	REDUCE cov: 44 ft: 64 corp: 23/476b lim: 4096 exec/s: 0 rss: 42Mb L: 25/109 MS: 4 ChangeBit-ChangeBinInt-ChangeASCIIInt-EraseBytes-
#707158	REDUCE cov: 44 ft: 64 corp: 23/474b lim: 4096 exec/s: 0 rss: 42Mb L: 17/109 MS: 5 CopyPart-CopyPart-ShuffleBytes-InsertByte-EraseBytes-
#731194	REDUCE cov: 44 ft: 64 corp: 23/469b lim: 4096 exec/s: 0 rss: 42Mb L: 36/109 MS: 1 EraseBytes-
#772258	REDUCE cov: 44 ft: 64 corp: 23/468b lim: 4096 exec/s: 0 rss: 42Mb L: 35/109 MS: 4 PersAutoDict-EraseBytes-CopyPart-EraseBytes- DE: "\001\000"-
#860104	REDUCE cov: 44 ft: 64 corp: 23/467b lim: 4096 exec/s: 0 rss: 42Mb L: 34/109 MS: 1 EraseBytes-
#970292	REDUCE cov: 44 ft: 64 corp: 23/465b lim: 4096 exec/s: 0 rss: 42Mb L: 29/109 MS: 3 EraseBytes-ChangeBit-CMP- DE: "\001\000"-
#996459	REDUCE cov: 44 ft: 64 corp: 23/463b lim: 4096 exec/s: 0 rss: 42Mb L: 27/109 MS: 2 ShuffleBytes-EraseBytes-
#997951	REDUCE cov: 44 ft: 64 corp: 23/462b lim: 4096 exec/s: 0 rss: 42Mb L: 108/108 MS: 2 EraseBytes-ChangeBinInt-
#1097324	REDUCE cov: 44 ft: 64 corp: 23/460b lim: 4096 exec/s: 0 rss: 42Mb L: 15/108 MS: 3 EraseBytes-CopyPart-EraseBytes-
#1342681	REDUCE cov: 44 ft: 64 corp: 23/459b lim: 4096 exec/s: 0 rss: 42Mb L: 21/108 MS: 2 ChangeBinInt-EraseBytes-
#1513892	REDUCE cov: 44 ft: 64 corp: 23/458b lim: 4096 exec/s: 1513892 rss: 42Mb L: 107/107 MS: 4 ChangeBit-ChangeByte-CopyPart-EraseBytes-
#1519009	REDUCE cov: 44 ft: 64 corp: 23/457b lim: 4096 exec/s: 1519009 rss: 42Mb L: 24/107 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#1757787	REDUCE cov: 44 ft: 64 corp: 23/456b lim: 4096 exec/s: 1757787 rss: 42Mb L: 20/107 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#1767128	REDUCE cov: 44 ft: 64 corp: 23/455b lim: 4096 exec/s: 1767128 rss: 42Mb L: 19/107 MS: 1 EraseBytes-
#1920035	REDUCE cov: 44 ft: 64 corp: 23/454b lim: 4096 exec/s: 1920035 rss: 42Mb L: 33/107 MS: 2 CrossOver-EraseBytes-
#2032752	REDUCE cov: 44 ft: 64 corp: 23/453b lim: 4096 exec/s: 2032752 rss: 42Mb L: 32/107 MS: 2 ChangeASCIIInt-EraseBytes-
#2034656	REDUCE cov: 44 ft: 64 corp: 23/451b lim: 4096 exec/s: 2034656 rss: 42Mb L: 25/107 MS: 4 EraseBytes-InsertByte-EraseBytes-PersAutoDict- DE: "\001\000"-
#2053189	REDUCE cov: 44 ft: 64 corp: 23/449b lim: 4096 exec/s: 2053189 rss: 42Mb L: 58/107 MS: 3 CrossOver-InsertByte-EraseBytes-
#2066373	REDUCE cov: 44 ft: 64 corp: 23/448b lim: 4096 exec/s: 2066373 rss: 42Mb L: 57/107 MS: 4 EraseBytes-CMP-ShuffleBytes-PersAutoDict- DE: "\001\000"-"\001\000"-
#2490226	REDUCE cov: 44 ft: 64 corp: 23/447b lim: 4096 exec/s: 2490226 rss: 42Mb L: 106/106 MS: 3 EraseBytes-ShuffleBytes-PersAutoDict- DE: "\001\000"-
#2507430	REDUCE cov: 44 ft: 64 corp: 23/446b lim: 4096 exec/s: 2507430 rss: 42Mb L: 23/106 MS: 4 CopyPart-EraseBytes-ChangeBinInt-CrossOver-
#2639607	REDUCE cov: 44 ft: 64 corp: 23/445b lim: 4096 exec/s: 2639607 rss: 42Mb L: 56/106 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#2685274	REDUCE cov: 44 ft: 64 corp: 23/443b lim: 4096 exec/s: 2685274 rss: 42Mb L: 23/106 MS: 2 CopyPart-EraseBytes-
#2808301	REDUCE cov: 44 ft: 64 corp: 23/442b lim: 4096 exec/s: 2808301 rss: 42Mb L: 55/106 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#2988819	REDUCE cov: 44 ft: 64 corp: 23/441b lim: 4096 exec/s: 1494409 rss: 42Mb L: 54/106 MS: 2 EraseBytes-ChangeBinInt-
#3158906	REDUCE cov: 44 ft: 64 corp: 23/439b lim: 4096 exec/s: 1579453 rss: 42Mb L: 21/106 MS: 2 CopyPart-EraseBytes-
#3836034	REDUCE cov: 44 ft: 64 corp: 23/434b lim: 4096 exec/s: 1918017 rss: 42Mb L: 101/101 MS: 3 ShuffleBytes-InsertRepeatedBytes-EraseBytes-
#3840430	REDUCE cov: 44 ft: 64 corp: 23/431b lim: 4096 exec/s: 1920215 rss: 42Mb L: 98/98 MS: 1 EraseBytes-
#3880845	REDUCE cov: 44 ft: 64 corp: 23/427b lim: 4096 exec/s: 1940422 rss: 42Mb L: 94/94 MS: 5 ChangeBit-EraseBytes-InsertByte-CopyPart-CopyPart-
#3888944	REDUCE cov: 44 ft: 64 corp: 23/425b lim: 4096 exec/s: 1944472 rss: 42Mb L: 92/92 MS: 4 PersAutoDict-EraseBytes-InsertByte-CMP- DE: "\377\377\377\377\377\377\377\377"-"\377\377\377\377"-
#4095766	REDUCE cov: 44 ft: 64 corp: 23/424b lim: 4096 exec/s: 2047883 rss: 42Mb L: 91/91 MS: 2 EraseBytes-CopyPart-
#4194304	pulse  cov: 44 ft: 64 corp: 23/424b lim: 4096 exec/s: 2097152 rss: 42Mb
#4221659	REDUCE cov: 44 ft: 64 corp: 23/422b lim: 4096 exec/s: 2110829 rss: 42Mb L: 52/91 MS: 3 ChangeBinInt-EraseBytes-CrossOver-
#4279078	REDUCE cov: 44 ft: 64 corp: 23/421b lim: 4096 exec/s: 2139539 rss: 42Mb L: 31/91 MS: 4 ChangeASCIIInt-EraseBytes-CMP-CopyPart- DE: "\377\377"-
#4360680	REDUCE cov: 44 ft: 64 corp: 23/420b lim: 4096 exec/s: 2180340 rss: 42Mb L: 90/90 MS: 2 CMP-EraseBytes- DE: "\000\000"-
#4479459	REDUCE cov: 44 ft: 64 corp: 23/419b lim: 4096 exec/s: 1493153 rss: 42Mb L: 51/90 MS: 4 ChangeByte-InsertByte-EraseBytes-CopyPart-
#4495416	REDUCE cov: 44 ft: 64 corp: 23/418b lim: 4096 exec/s: 1498472 rss: 42Mb L: 50/90 MS: 2 CrossOver-EraseBytes-
#4667775	REDUCE cov: 44 ft: 64 corp: 23/417b lim: 4096 exec/s: 1555925 rss: 42Mb L: 89/89 MS: 4 ChangeByte-ShuffleBytes-CopyPart-EraseBytes-
#4914759	REDUCE cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 1638253 rss: 42Mb L: 86/86 MS: 4 EraseBytes-ChangeByte-ChangeBit-CopyPart-
#4915933	REDUCE cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 1638644 rss: 42Mb L: 84/84 MS: 4 ChangeByte-CrossOver-ChangeBinInt-EraseBytes-
#4951627	REDUCE cov: 44 ft: 64 corp: 23/411b lim: 4096 exec/s: 1650542 rss: 42Mb L: 49/84 MS: 4 EraseBytes-ShuffleBytes-ChangeByte-ChangeBinInt-
#4961362	REDUCE cov: 44 ft: 64 corp: 23/410b lim: 4096 exec/s: 1653787 rss: 42Mb L: 83/83 MS: 5 CopyPart-ChangeByte-ShuffleBytes-ChangeBit-EraseBytes-
#4987003	REDUCE cov: 44 ft: 64 corp: 23/408b lim: 4096 exec/s: 1662334 rss: 42Mb L: 81/81 MS: 1 EraseBytes-
#5125291	REDUCE cov: 44 ft: 64 corp: 23/406b lim: 4096 exec/s: 1708430 rss: 42Mb L: 79/79 MS: 3 InsertByte-EraseBytes-CopyPart-
#5193338	REDUCE cov: 44 ft: 64 corp: 23/404b lim: 4096 exec/s: 1731112 rss: 42Mb L: 77/77 MS: 2 ShuffleBytes-EraseBytes-
#5350452	REDUCE cov: 44 ft: 64 corp: 23/403b lim: 4096 exec/s: 1783484 rss: 42Mb L: 30/77 MS: 4 CrossOver-ChangeByte-EraseBytes-EraseBytes-
#5352183	REDUCE cov: 44 ft: 64 corp: 23/402b lim: 4096 exec/s: 1784061 rss: 42Mb L: 29/77 MS: 1 EraseBytes-
#5929266	REDUCE cov: 44 ft: 64 corp: 23/400b lim: 4096 exec/s: 1482316 rss: 42Mb L: 47/77 MS: 3 ChangeASCIIInt-CopyPart-EraseBytes-
#6628819	REDUCE cov: 44 ft: 64 corp: 23/399b lim: 4096 exec/s: 1657204 rss: 42Mb L: 46/77 MS: 3 ChangeByte-EraseBytes-CrossOver-
#8267098	REDUCE cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1653419 rss: 42Mb L: 45/77 MS: 4 ChangeBit-PersAutoDict-CopyPart-EraseBytes- DE: "\001\000"-
#8388608	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1677721 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1525201 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1525201 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1491308 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1491308 rss: 42Mb
#179817443	DONE   cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1486094 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000" # Uses: 2386643
"\000\000\000\000\000\000\000\004" # Uses: 2316591
"\377\377" # Uses: 2421586
"\377\377\377\377\377\377\377\377" # Uses: 2317799
"\000\000" # Uses: 2415931
"\001\000" # Uses: 2409818
"\377\377\377\377" # Uses: 2323543
###### End of recommended dictionary. ######
Done 179817443 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.Toh3FQnncq corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.Tfa0pYTfpw corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#29217769	REDUCE cov: 247 ft: 678 corp: 125/9730b lim: 4096 exec/s: 258564 rss: 43Mb L: 31/659 MS: 2 EraseBytes-ChangeBit-
#29413557	REDUCE cov: 247 ft: 678 corp: 125/9728b lim: 4096 exec/s: 258013 rss: 43Mb L: 90/659 MS: 3 CopyPart-EraseBytes-InsertByte-
#29922465	REDUCE cov: 247 ft: 678 corp: 125/9726b lim: 4096 exec/s: 257952 rss: 43Mb L: 61/659 MS: 3 ChangeBinInt-ChangeBinInt-EraseBytes-
#29991166	REDUCE cov: 247 ft: 678 corp: 125/9724b lim: 4096 exec/s: 258544 rss: 43Mb L: 212/659 MS: 1 EraseBytes-
#30048935	REDUCE cov: 247 ft: 678 corp: 125/9719b lim: 4096 exec/s: 256828 rss: 43Mb L: 125/659 MS: 4 PersAutoDict-ChangeByte-ChangeASCIIInt-EraseBytes- DE: "\377\377\377\377\377\011test\000\000\034\000\001"-
#30051523	REDUCE cov: 247 ft: 678 corp: 125/9717b lim: 4096 exec/s: 256850 rss: 43Mb L: 54/659 MS: 3 ChangeBit-EraseBytes-CMP- DE: "\006\000\000\000\000\000\000\000"-
#30207469	REDUCE cov: 247 ft: 678 corp: 125/9716b lim: 4096 exec/s: 258183 rss: 43Mb L: 36/659 MS: 1 EraseBytes-
#30302102	REDUCE cov: 247 ft: 678 corp: 125/9715b lim: 4096 exec/s: 256797 rss: 43Mb L: 239/659 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: ";\000\000\000\000\000\000\000"-
#30434233	REDUCE cov: 247 ft: 678 corp: 125/9714b lim: 4096 exec/s: 257917 rss: 43Mb L: 37/659 MS: 1 EraseBytes-
#30762454	REDUCE cov: 247 ft: 678 corp: 125/9712b lim: 4096 exec/s: 258508 rss: 43Mb L: 122/659 MS: 1 EraseBytes-
#30773003	REDUCE cov: 247 ft: 678 corp: 125/9705b lim: 4096 exec/s: 258596 rss: 43Mb L: 83/659 MS: 4 InsertRepeatedBytes-InsertByte-ChangeBinInt-EraseBytes-
#30953885	REDUCE cov: 247 ft: 678 corp: 125/9701b lim: 4096 exec/s: 257949 rss: 43Mb L: 71/659 MS: 2 ChangeBit-EraseBytes-
#31025470	DONE   cov: 247 ft: 678 corp: 125/9701b lim: 4096 exec/s: 256408 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000" # Uses: 56389
"\377\377\377\377\377\377\377\011" # Uses: 55953
"\022\000\000\000\000\000\000\000" # Uses: 56775
"\001\000\000\000\000\000\000\030" # Uses: 56488
"\377\377\377\377\377\377\377\007" # Uses: 56490
"\010\000\000\000\000\000\000\000" # Uses: 56826
"\003www\006google\003com\000\000\006\000\001" # Uses: 55406
"\013\000" # Uses: 56658
"\000\001\000\001\315\355\377\367\374\210\010\000\000\000\000\000\000\000\000\001" # Uses: 56026
"F\000\000\000\000\000\000\000" # Uses: 56912
"\000\000\000\000\000\000\000\000" # Uses: 56147
"\004name\001\000\001\300\014\000\005\000\001\000\001l\004test\000\000\034\000\001" # Uses: 54406
"\001\000\000\000\000\000\000\000" # Uses: 56366
"\377\377\377\325" # Uses: 56636
"\000\030" # Uses: 56387
"\000\000\000\000\000\000\000\012" # Uses: 56676
"\371\377\377\377" # Uses: 56077
"\000\000\000\373" # Uses: 56479
"\000\000\000\000\000\000\0000" # Uses: 56381
"\003www\006googl\000\003com\000\000\001\000\001" # Uses: 55873
"!\000\000\000\000\000\000\000" # Uses: 56233
"?\000\000\000\000\000\000\000" # Uses: 56356
"\377\377\377\377\377\011test\000\000\034\000\001" # Uses: 56049
"\377\377\377\377\377\377\377\377" # Uses: 56064
"\376\377\377\377" # Uses: 55847
"\004name\004test\000\000\034\000\001" # Uses: 55840
"\0007" # Uses: 56254
"\004name\004test\000\000\034\000\001\000\000)\022\000\000" # Uses: 55152
";\000\000\000\000\000\000\000" # Uses: 55946
"\377\372" # Uses: 56017
"\003www\006go\321gle\003com\000\000\001\000\001" # Uses: 54787
"\001\000\000\000\000\000\000\006" # Uses: 55104
"\377\377\377\377\377\377\377-" # Uses: 55286
"\377\377\377\377\377\377\377\012" # Uses: 53982
"\003www\006goog" # Uses: 53451
"\000\000\000\012" # Uses: 52833
"\004\000" # Uses: 51523
"\003www\006google\003com\000\000\001\000\001" # Uses: 50362
"\012\252\252\252\252\252\252\252" # Uses: 50207
"\003www\006test\000\000\034\000\001\000\000)\020\000\000\000\000\000\000\010\000\017\000\004\000\017h\377\377\377\377\011tee\003com\000\000\001\000\001" # Uses: 46313
"z\000" # Uses: 48708
"\003www\006gotgle\003com\000\000\001\000\001" # Uses: 45214
"\326\377\377\377" # Uses: 39848
"\003\000" # Uses: 39627
"\000\001\000\000\000\000\000\000" # Uses: 39046
"f\000\000\000" # Uses: 38998
"\000\000\000\000" # Uses: 38677
"\004\000\000\000\000\000\000\000" # Uses: 35749
"\000\201\200\000\001" # Uses: 34368
"\377\377\377\377\377\377\377\016" # Uses: 34408
"\024\000" # Uses: 33731
"\000\000\000\000\000\000\000\021" # Uses: 32977
"\001\000\000\006" # Uses: 28511
"\000\000\000\000\000\000\000\001" # Uses: 28300
"\000\205" # Uses: 26323
"\001\374" # Uses: 19497
"\003www\006goocg\003loem\000\000\001\000\001" # Uses: 19236
"\003www\006gv\000gle\003com\000\000\001\000\001" # Uses: 17921
"\377\377\377\217" # Uses: 11183
"\004name\004t\004\000t\000\000\034\000\001" # Uses: 9518
";\000\000\000" # Uses: 6942
"j\000\000\000" # Uses: 5810
"\001\000\000\000\000\000\000\021" # Uses: 3263
"\006\000\000\000\000\000\000\000" # Uses: 1376
###### End of recommended dictionary. ######
Done 31025470 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.Tfa0pYTfpw corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.XFVAbd6Tav corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 122
```
#838391	REDUCE cov: 101 ft: 278 corp: 56/2368b lim: 4096 exec/s: 0 rss: 42Mb L: 120/132 MS: 3 PersAutoDict-CMP-EraseBytes- DE: "\000\000\000\000"-"\005\000\000\000"-
#901962	REDUCE cov: 101 ft: 278 corp: 56/2367b lim: 4096 exec/s: 0 rss: 42Mb L: 21/132 MS: 1 EraseBytes-
#909143	REDUCE cov: 101 ft: 278 corp: 56/2365b lim: 4096 exec/s: 0 rss: 42Mb L: 120/132 MS: 1 EraseBytes-
#1525225	NEW    cov: 101 ft: 282 corp: 57/2493b lim: 4096 exec/s: 1525225 rss: 42Mb L: 128/132 MS: 2 ChangeBinInt-CopyPart-
#1792262	NEW    cov: 101 ft: 286 corp: 58/2621b lim: 4096 exec/s: 896131 rss: 42Mb L: 128/132 MS: 2 ChangeBinInt-CopyPart-
#2097152	pulse  cov: 101 ft: 286 corp: 58/2621b lim: 4096 exec/s: 1048576 rss: 42Mb
#2384718	REDUCE cov: 101 ft: 286 corp: 58/2620b lim: 4096 exec/s: 1192359 rss: 42Mb L: 21/132 MS: 1 EraseBytes-
#2385009	NEW    cov: 101 ft: 290 corp: 59/2748b lim: 4096 exec/s: 1192504 rss: 42Mb L: 128/132 MS: 1 CopyPart-
#2719790	NEW    cov: 101 ft: 294 corp: 60/2876b lim: 4096 exec/s: 906596 rss: 42Mb L: 128/132 MS: 1 CopyPart-
#2730586	REDUCE cov: 101 ft: 294 corp: 60/2875b lim: 4096 exec/s: 910195 rss: 42Mb L: 64/132 MS: 1 EraseBytes-
#3688432	NEW    cov: 101 ft: 304 corp: 61/3003b lim: 4096 exec/s: 922108 rss: 42Mb L: 128/132 MS: 1 CopyPart-
#3902277	REDUCE cov: 101 ft: 304 corp: 61/2964b lim: 4096 exec/s: 975569 rss: 42Mb L: 81/132 MS: 5 ChangeByte-ShuffleBytes-EraseBytes-ShuffleBytes-ChangeBit-
#3963118	REDUCE cov: 101 ft: 304 corp: 61/2962b lim: 4096 exec/s: 990779 rss: 42Mb L: 79/132 MS: 1 EraseBytes-
#4032795	NEW    cov: 101 ft: 308 corp: 62/3090b lim: 4096 exec/s: 1008198 rss: 42Mb L: 128/132 MS: 2 ChangeBit-CopyPart-
#4033101	REDUCE cov: 101 ft: 308 corp: 62/3070b lim: 4096 exec/s: 1008275 rss: 42Mb L: 59/132 MS: 1 EraseBytes-
#4192657	NEW    cov: 101 ft: 309 corp: 63/3198b lim: 4096 exec/s: 838531 rss: 42Mb L: 128/132 MS: 1 CopyPart-
#4194304	pulse  cov: 101 ft: 309 corp: 63/3198b lim: 4096 exec/s: 838860 rss: 42Mb
#5065785	REDUCE cov: 101 ft: 309 corp: 63/3197b lim: 4096 exec/s: 844297 rss: 42Mb L: 58/132 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#6335238	REDUCE cov: 101 ft: 309 corp: 63/3195b lim: 4096 exec/s: 905034 rss: 42Mb L: 19/132 MS: 3 ShuffleBytes-EraseBytes-ChangeBit-
#8388608	pulse  cov: 101 ft: 309 corp: 63/3195b lim: 4096 exec/s: 838860 rss: 42Mb
#12482949	REDUCE cov: 101 ft: 309 corp: 63/3194b lim: 4096 exec/s: 832196 rss: 42Mb L: 57/132 MS: 1 EraseBytes-
#13297315	REDUCE cov: 101 ft: 309 corp: 63/3193b lim: 4096 exec/s: 782195 rss: 42Mb L: 56/132 MS: 1 EraseBytes-
#14025154	REDUCE cov: 101 ft: 309 corp: 63/3182b lim: 4096 exec/s: 825009 rss: 42Mb L: 10/132 MS: 4 CopyPart-EraseBytes-EraseBytes-CrossOver-
#16050487	REDUCE cov: 101 ft: 309 corp: 63/3180b lim: 4096 exec/s: 802524 rss: 42Mb L: 126/132 MS: 3 CMP-EraseBytes-ChangeBit- DE: " \000\000\000\000\000\000\000"-
#16777216	pulse  cov: 101 ft: 309 corp: 63/3180b lim: 4096 exec/s: 798915 rss: 42Mb
#21818832	REDUCE cov: 101 ft: 309 corp: 63/3179b lim: 4096 exec/s: 779244 rss: 42Mb L: 8/132 MS: 5 CopyPart-CopyPart-EraseBytes-ChangeBinInt-ShuffleBytes-
#23388056	REDUCE cov: 101 ft: 309 corp: 63/3128b lim: 4096 exec/s: 779601 rss: 42Mb L: 77/132 MS: 4 ChangeByte-ShuffleBytes-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#23773769	REDUCE cov: 101 ft: 309 corp: 63/3125b lim: 4096 exec/s: 792458 rss: 42Mb L: 74/132 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#23802255	REDUCE cov: 101 ft: 309 corp: 63/3110b lim: 4096 exec/s: 793408 rss: 42Mb L: 59/132 MS: 1 EraseBytes-
#24085341	REDUCE cov: 101 ft: 309 corp: 63/3102b lim: 4096 exec/s: 776946 rss: 42Mb L: 51/132 MS: 1 EraseBytes-
#24996644	REDUCE cov: 101 ft: 309 corp: 63/3099b lim: 4096 exec/s: 781145 rss: 42Mb L: 125/132 MS: 3 EraseBytes-ChangeByte-ChangeBinInt-
#25065170	REDUCE cov: 101 ft: 309 corp: 63/3095b lim: 4096 exec/s: 783286 rss: 42Mb L: 47/132 MS: 1 EraseBytes-
#31055989	REDUCE cov: 101 ft: 309 corp: 63/3094b lim: 4096 exec/s: 776399 rss: 42Mb L: 20/132 MS: 4 ChangeBinInt-ChangeBit-ChangeBinInt-EraseBytes-
#31348474	REDUCE cov: 101 ft: 309 corp: 63/3082b lim: 4096 exec/s: 783711 rss: 42Mb L: 3/132 MS: 5 ChangeByte-EraseBytes-EraseBytes-EraseBytes-EraseBytes-
#33554432	pulse  cov: 101 ft: 309 corp: 63/3082b lim: 4096 exec/s: 780335 rss: 42Mb
#35235089	REDUCE cov: 101 ft: 309 corp: 63/2999b lim: 4096 exec/s: 783001 rss: 42Mb L: 45/132 MS: 5 ChangeBinInt-EraseBytes-EraseBytes-CopyPart-EraseBytes-
#35740596	REDUCE cov: 101 ft: 309 corp: 63/2991b lim: 4096 exec/s: 776969 rss: 42Mb L: 37/132 MS: 2 EraseBytes-ChangeBit-
#37689623	REDUCE cov: 101 ft: 309 corp: 63/2988b lim: 4096 exec/s: 785200 rss: 42Mb L: 53/132 MS: 2 ChangeASCIIInt-EraseBytes-
#38880553	REDUCE cov: 101 ft: 309 corp: 63/2905b lim: 4096 exec/s: 777611 rss: 42Mb L: 45/132 MS: 5 EraseBytes-EraseBytes-ChangeByte-EraseBytes-EraseBytes-
#39177925	REDUCE cov: 101 ft: 309 corp: 63/2889b lim: 4096 exec/s: 783558 rss: 42Mb L: 112/132 MS: 2 EraseBytes-ChangeBit-
#41040667	REDUCE cov: 101 ft: 309 corp: 63/2887b lim: 4096 exec/s: 789243 rss: 42Mb L: 19/132 MS: 2 ChangeBit-EraseBytes-
#41307019	REDUCE cov: 101 ft: 309 corp: 63/2885b lim: 4096 exec/s: 779377 rss: 42Mb L: 19/132 MS: 2 ChangeBit-EraseBytes-
#44580343	REDUCE cov: 101 ft: 309 corp: 63/2884b lim: 4096 exec/s: 782111 rss: 42Mb L: 9/132 MS: 4 ChangeBit-EraseBytes-ChangeBinInt-ChangeBit-
#44751845	REDUCE cov: 101 ft: 309 corp: 63/2868b lim: 4096 exec/s: 785120 rss: 42Mb L: 109/132 MS: 2 EraseBytes-ChangeBit-
#45542268	REDUCE cov: 101 ft: 309 corp: 63/2867b lim: 4096 exec/s: 785211 rss: 42Mb L: 18/132 MS: 3 ChangeBit-EraseBytes-InsertByte-
#46602710	REDUCE cov: 101 ft: 309 corp: 63/2862b lim: 4096 exec/s: 789876 rss: 42Mb L: 14/132 MS: 2 ChangeBinInt-EraseBytes-
#49460602	REDUCE cov: 101 ft: 309 corp: 63/2856b lim: 4096 exec/s: 785088 rss: 42Mb L: 39/132 MS: 2 EraseBytes-ChangeByte-
#56535295	REDUCE cov: 101 ft: 309 corp: 63/2852b lim: 4096 exec/s: 785212 rss: 42Mb L: 14/132 MS: 3 ShuffleBytes-EraseBytes-CrossOver-
#61413018	REDUCE cov: 101 ft: 309 corp: 63/2850b lim: 4096 exec/s: 787346 rss: 42Mb L: 13/132 MS: 3 ChangeByte-CrossOver-EraseBytes-
#61531462	REDUCE cov: 101 ft: 309 corp: 63/2847b lim: 4096 exec/s: 788864 rss: 42Mb L: 11/132 MS: 4 CopyPart-ChangeBinInt-EraseBytes-CopyPart-
#61593773	REDUCE cov: 101 ft: 309 corp: 63/2842b lim: 4096 exec/s: 789663 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#61846189	REDUCE cov: 101 ft: 309 corp: 63/2841b lim: 4096 exec/s: 792899 rss: 42Mb L: 7/132 MS: 1 EraseBytes-
#66221697	REDUCE cov: 101 ft: 309 corp: 63/2840b lim: 4096 exec/s: 788353 rss: 42Mb L: 5/132 MS: 3 ChangeBit-EraseBytes-ChangeBinInt-
#67108864	pulse  cov: 101 ft: 309 corp: 63/2840b lim: 4096 exec/s: 789516 rss: 42Mb
#67509836	REDUCE cov: 101 ft: 309 corp: 63/2834b lim: 4096 exec/s: 794233 rss: 42Mb L: 8/132 MS: 4 EraseBytes-ChangeBit-InsertByte-CopyPart-
#70010943	REDUCE cov: 101 ft: 309 corp: 63/2828b lim: 4096 exec/s: 795578 rss: 42Mb L: 31/132 MS: 2 ChangeBinInt-EraseBytes-
#70729378	REDUCE cov: 101 ft: 309 corp: 63/2827b lim: 4096 exec/s: 794712 rss: 42Mb L: 4/132 MS: 5 EraseBytes-ChangeBit-CopyPart-ChangeBit-ChangeBit-
#71092450	REDUCE cov: 101 ft: 309 corp: 63/2824b lim: 4096 exec/s: 789916 rss: 42Mb L: 125/132 MS: 2 EraseBytes-ChangeBit-
#71337236	REDUCE cov: 101 ft: 309 corp: 63/2821b lim: 4096 exec/s: 792635 rss: 42Mb L: 122/132 MS: 1 EraseBytes-
#72711897	REDUCE cov: 101 ft: 309 corp: 63/2811b lim: 4096 exec/s: 790346 rss: 42Mb L: 112/132 MS: 1 EraseBytes-
#85325619	REDUCE cov: 101 ft: 309 corp: 63/2805b lim: 4096 exec/s: 797435 rss: 42Mb L: 33/132 MS: 2 EraseBytes-ChangeBinInt-
#89242769	REDUCE cov: 101 ft: 309 corp: 63/2788b lim: 4096 exec/s: 796810 rss: 42Mb L: 95/132 MS: 5 ShuffleBytes-ChangeBit-EraseBytes-ChangeByte-ChangeByte-
#94882924	REDUCE cov: 101 ft: 309 corp: 63/2787b lim: 4096 exec/s: 797335 rss: 42Mb L: 20/132 MS: 5 ShuffleBytes-EraseBytes-InsertByte-EraseBytes-ChangeBinInt-
#95800619	REDUCE cov: 101 ft: 309 corp: 63/2771b lim: 4096 exec/s: 798338 rss: 42Mb L: 17/132 MS: 5 ShuffleBytes-ChangeBinInt-EraseBytes-EraseBytes-ChangeBit-
#96385069	DONE   cov: 101 ft: 309 corp: 63/2771b lim: 4096 exec/s: 796570 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000" # Uses: 770671
"\014\000\000\000\000\000\000\000" # Uses: 764869
"\003\000\000\000\000\000\000\000" # Uses: 763993
"\377\377\377\377" # Uses: 771166
"\000\000\000\000\000\000\000\000" # Uses: 762767
"\377\377\377\377\377\377\377\177" # Uses: 763472
"\006\000\000\000" # Uses: 768379
"\012\000\000\000" # Uses: 768375
"\017\000" # Uses: 771352
"\000\201" # Uses: 769229
"\005\000\000\000" # Uses: 763048
" \000\000\000\000\000\000\000" # Uses: 626284
###### End of recommended dictionary. ######
Done 96385069 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.XFVAbd6Tav corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.VlnnqFghnj corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"!\000\000\000\000\000\000\000" # Uses: 852
"\011\000\000\000" # Uses: 779
"^\000" # Uses: 841
"\025\000" # Uses: 835
"\341\000\000\000\000\000\000\000" # Uses: 792
"\006\000\000\000\000\000\000\000" # Uses: 817
"\356\372\377\377" # Uses: 734
"\376\300\000\000" # Uses: 807
"_\000" # Uses: 821
"%\000\000\000\000\000\000\000" # Uses: 808
"\000\312" # Uses: 749
"\203\002\000\000\000\000\000\000" # Uses: 721
"\001\000\000+" # Uses: 756
"\0018" # Uses: 752
"\033\000\000\000" # Uses: 706
",5\377\377" # Uses: 751
"\003\004\364\377" # Uses: 716
"V\034\376\377" # Uses: 698
"l\001\000\000\000\000\000\000" # Uses: 704
"\000\000\000\011" # Uses: 717
"\001\012" # Uses: 743
"V\000\000\000" # Uses: 699
"\377\032" # Uses: 671
"]\000\000\000" # Uses: 678
"<\000\000\000" # Uses: 727
"\003\000" # Uses: 658
"\001\000\000\000\000\000\000\006" # Uses: 646
"\007\000\000\000\000\000\000\000" # Uses: 652
"\377\377\017\000" # Uses: 672
">\001\000\000\000\000\000\000" # Uses: 664
"\377\000\000\000" # Uses: 594
"W\000" # Uses: 680
"\001\000\000?" # Uses: 670
"\012\000\000\000\000\000\000\000" # Uses: 619
"\000\000\374\300" # Uses: 585
"\362\001\000\000\000\000\000\000" # Uses: 623
" \000\000\000\000\000\000\000" # Uses: 610
"\000\000\000\000\000\000\000\015" # Uses: 549
"\021\000\000\000" # Uses: 575
"\001\000\000\037" # Uses: 562
"\001\000\000\004" # Uses: 536
"\001\000\000\000\000\000\000\007" # Uses: 550
"\000M" # Uses: 522
"\000\375" # Uses: 405
"\000\014" # Uses: 444
"\376\377\377\377\377\377\377\017" # Uses: 425
"\010\000" # Uses: 446
"\377\377\377\377\377\377\377\017" # Uses: 388
"\000\000\000;" # Uses: 429
"\000\000\000\000\000\000\000\001" # Uses: 371
"\025\000\000\000\000\000\000\000" # Uses: 384
"\001\000\000\000\000\000\032\230" # Uses: 332
"\215\011\000\000\000\000\000\000" # Uses: 346
"\000\000\0008" # Uses: 330
"\000\000\000\000\000\000\000*" # Uses: 343
"Y\000" # Uses: 290
"\377\377\377\377\377\377\377j" # Uses: 305
"\376\376\000\000" # Uses: 281
"\000\000\000\036" # Uses: 234
"\000\000\000U" # Uses: 284
"\013\000" # Uses: 219
"\000\005" # Uses: 191
"J\200\377\377" # Uses: 169
"0\001\000\000\000\000\000\000" # Uses: 167
"\020\000\000\000\000\000\000\000" # Uses: 148
"\001\010" # Uses: 135
"\033\000\000\000\000\000\000\000" # Uses: 164
"\376\000\000\000" # Uses: 176
"\376\377\377\325" # Uses: 134
"\001\000\000\000\000\000\000\\" # Uses: 135
"\020\360" # Uses: 69
"\"\000" # Uses: 77
"\031\000\000\000" # Uses: 49
"\000\000\000\010" # Uses: 55
"\000\000\240\377" # Uses: 34
"\035\000\000\000" # Uses: 24
"]\000" # Uses: 23
"\013\000\000\000\000\000\000\000" # Uses: 31
###### End of recommended dictionary. ######
Done 1644490 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.VlnnqFghnj corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.1YbOPYMfeK corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\013\013a=bb\013\013\013\013\013" # Uses: 339
"\013\013\013\013\013\013\013\013\013\013\013" # Uses: 395
"\005\000" # Uses: 312
"\000T" # Uses: 338
"\000\000\000\017" # Uses: 351
"?\010" # Uses: 308
"\011\011\011\025\025\025\025\000\011" # Uses: 301
"\000\006\000\000\000\000\000\000" # Uses: 304
"\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026" # Uses: 338
"\026\026\026\026\026\000" # Uses: 278
"\000\003" # Uses: 337
"@=ff" # Uses: 343
"\000\000\001\000" # Uses: 309
"\377\377\377~" # Uses: 299
"\000\000\000\000\000\000\000\020" # Uses: 290
"\376\000\000\000\000\000\000\000" # Uses: 295
"\000\000\000\003" # Uses: 289
"\026\026\026\026\000\000" # Uses: 308
"\320\006\000\000" # Uses: 275
"\025\000" # Uses: 303
"\021\000\000\000" # Uses: 303
"\000\010" # Uses: 257
"\000\000\000\000\000\000\000\000\000\000\000\000\000(\000\000" # Uses: 265
"\377\377" # Uses: 242
"   2   \006\000\000\000\000\000\000\000 " # Uses: 254
"\024\000\000\000" # Uses: 243
"\377\377\377\377\377\377\377x" # Uses: 246
"\005\005\005\005\005\000\010\000" # Uses: 245
"\001\001\001\021\001" # Uses: 278
"\001\000\001p" # Uses: 213
" \376\377\377" # Uses: 247
"\005\005\005\005\001" # Uses: 237
"               \000" # Uses: 232
"\000\031" # Uses: 267
"\017\017\010\000\017\000\026\001\003GET\017\017\017" # Uses: 189
"\002\350\272.\213\242\350\272" # Uses: 227
"\001\000\000\015" # Uses: 215
"]t\321E\027]t\001" # Uses: 197
"\001\000\000R" # Uses: 186
"   2            " # Uses: 189
"C\000\000\000" # Uses: 206
"\005\005\005\005:" # Uses: 188
"\026\026\026" # Uses: 157
"\012\000" # Uses: 197
"\000\000\000\000\000\000\001|" # Uses: 171
"\014\000" # Uses: 144
"\000\000\000\000\000\000\000\010" # Uses: 151
"\014\014\014\014\014\014\014\014\014\014\014" # Uses: 154
"\377\002\000\000\000\000\000\000" # Uses: 164
"\001\000\000\031" # Uses: 156
"\000\000\000\000\000\000\000," # Uses: 143
"\000\000\000\000\000\000\003\000" # Uses: 141
"\004\000" # Uses: 131
"\252\252\252\252\252\252\252\002" # Uses: 125
"\014\000\000\000" # Uses: 143
"\005\005\005\005\377" # Uses: 134
"2c\034\000\000\000\000\000" # Uses: 124
"?\000\000\000" # Uses: 108
"\377#" # Uses: 112
"\000m" # Uses: 112
"\255\000\000\000\000\000\000\000" # Uses: 94
"\000\000\000\000\000\000\000\000\000\000\000\000\010\000\000\000" # Uses: 105
"      \000\000\000\006\007\000\000\000\000\000" # Uses: 84
"\000\000\001p" # Uses: 92
"+\001\000\000\000\000\000\000" # Uses: 103
"\000\000\000\000\000\000\000 " # Uses: 76
"\020\340" # Uses: 69
"\026\026\026\026\026\026" # Uses: 64
"\002\005\005\005\005" # Uses: 50
"\004\000\000\000\000\000\000\000" # Uses: 41
"\031\000\000\000\000\000\000\000" # Uses: 27
"\201\000\000\000" # Uses: 23
"\000\000\000\000\000\000\000\017" # Uses: 5
"\021               " # Uses: 7
"\366\377\024" # Uses: 5
"\000\000\000\000\000\022\232&" # Uses: 8
"\005UUUUUUU" # Uses: 4
"\032\000\000\000\000\000\000\000" # Uses: 4
###### End of recommended dictionary. ######
Done 1415600 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.1YbOPYMfeK corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.l3EMDvmv1n corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000$" # Uses: 808
"\001\000\000\000\000\000\000\255" # Uses: 794
"\000\000\000\000\000\000\000\263" # Uses: 785
"n\000\000\000\000\000\000\000" # Uses: 796
"\377\003" # Uses: 819
"\355\000\000\000" # Uses: 790
"\001\000\000\000\000\002\021\023" # Uses: 777
"\002\007\000\000\000\000\000\000" # Uses: 758
"\377\000\000\000" # Uses: 785
"\227\001\000\000\000\000\000\000" # Uses: 798
">\001\000\000\000\000\000\000" # Uses: 765
" \000\000\000\000\000\000\000" # Uses: 750
"\021\000" # Uses: 747
"\000\377\376L" # Uses: 712
"\377\377\002\227" # Uses: 707
"q\000\000\000\000\000\000\000" # Uses: 747
"\330\000\000\000" # Uses: 733
"\266\002\000\000" # Uses: 783
"\007\000\000\000" # Uses: 707
"\001ea\207" # Uses: 750
"\023\000\000\000\000\000\000\000" # Uses: 732
"\377\001" # Uses: 720
"\254\000\000\000\000\000\000\000" # Uses: 701
"\003\000\000\000\000\000\000\000" # Uses: 644
"\001\000" # Uses: 682
"\304 \345\000" # Uses: 697
"\002\037" # Uses: 693
"\000\000\000\000\000\000\000\012" # Uses: 652
"\001\000\0008" # Uses: 624
"\000\000\000\000\000\000\0012" # Uses: 557
"\000\005" # Uses: 538
"\377\377\377\377\377\377\000\322" # Uses: 559
"\251\000\000\000" # Uses: 582
"\021\003" # Uses: 596
"\001\000\000\000\000\000\000\010" # Uses: 582
"\377\377\377\377\377\377\377\000" # Uses: 560
"W>\000\000" # Uses: 558
"\002\000" # Uses: 501
"\377\377\377\377\377\377\377." # Uses: 541
"C\001k\000" # Uses: 486
"\377o`r" # Uses: 514
"\377\377\377\377\377\377\377\012" # Uses: 530
"\261Le\000" # Uses: 470
"\377\364" # Uses: 463
"\000\000\000\000\000\000 \014" # Uses: 502
"\000\000\000\000\000\000\000x" # Uses: 431
"\377\377\377\377\377\377\377\007" # Uses: 387
"U\002\000\000\000\000\000\000" # Uses: 407
"\001f" # Uses: 471
"\273.2\000" # Uses: 411
"N\376\357\000" # Uses: 399
"\030\000" # Uses: 396
"\030\003\000\000\000\000\000\000" # Uses: 414
"9\000\000\000\000\000\000\000" # Uses: 403
"e\001\000\000\000\000\000\000" # Uses: 350
"\000\000\001." # Uses: 383
"\377\377\377\036" # Uses: 368
"\205\011\000\000\000\000\000\000" # Uses: 366
"\377\377\003W" # Uses: 364
"]\004\000\000" # Uses: 336
"\000\012\000\000" # Uses: 355
"\001\000\000\000\000\000\001\207" # Uses: 335
"\001\000\000\000\000\000\000\003" # Uses: 334
"\000\000\327\366" # Uses: 280
"\001\004\342\331" # Uses: 296
"\002\201" # Uses: 288
"\377\377" # Uses: 240
"\377\036\377\365" # Uses: 176
"\001\000\000\000\000\000\000," # Uses: 178
"\336\005" # Uses: 160
"\252\252\252\252\252\252\252\012" # Uses: 158
"\006\000\000\000" # Uses: 125
"\377\000\276t" # Uses: 127
"\001\377\377\251" # Uses: 115
"\225\377,\000" # Uses: 114
"\001\000\000\011" # Uses: 44
"\000\014\377\376" # Uses: 14
"\000\000\000\002" # Uses: 3
###### End of recommended dictionary. ######
Done 1558706 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.l3EMDvmv1n corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.nM3tbJb68i corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\264\000\000\000\000\000\000\000" # Uses: 646
"UnknownFramePayload 4" # Uses: 559
"\001\000\000\224" # Uses: 633
"\000\000\000\000\000\000\000\002" # Uses: 599
"\377GTT" # Uses: 584
"\260\000\000\000\000\000\000\000" # Uses: 598
"\0272\000\000\000\000\000\000" # Uses: 583
"\000\000\032J" # Uses: 562
"\033R" # Uses: 607
"\000\000\000\000\000\000\000r" # Uses: 593
"\377\377\377\003" # Uses: 616
"\001\000\000}" # Uses: 543
"\377\377\377\377\377\377\377_" # Uses: 547
"\031\000\000\000" # Uses: 557
"o\000\000\000" # Uses: 528
"\001\000\000f" # Uses: 557
"_\000\000\000\000\000\000\000" # Uses: 524
"\000\000\000\000\000\000\000\034" # Uses: 524
";\000\000\000\000\000\000\000" # Uses: 456
"\034\000" # Uses: 518
"\000\000\000\000\000\000\000\006" # Uses: 464
"\001\000\000\000\000\010\020\212" # Uses: 448
"\377\377\377\005" # Uses: 471
"\356\000\000\000\000\000\000\000" # Uses: 467
"\035\000" # Uses: 460
"Z\000\000\000" # Uses: 467
"\377\377\377\377\377\377\377\037" # Uses: 416
"\002\021\000\000\000\000\000\000" # Uses: 383
"+\000\000\000\000\000\000\000" # Uses: 438
"\237\000\000\000\000\000\000\000" # Uses: 429
"\377\377\377\377\377\377\377\034" # Uses: 443
"1\032" # Uses: 368
"\377\377\377\006" # Uses: 376
"\377\022" # Uses: 370
"\377\010\011\011" # Uses: 350
"\000\270" # Uses: 358
"\000\000\000\000\000\000\000\234" # Uses: 335
"=/" # Uses: 324
"K\000" # Uses: 286
"\001\237" # Uses: 331
"\027\000\000\000" # Uses: 331
"\020\000" # Uses: 306
"\377\377\377\377\377\377\377*" # Uses: 287
"\273\015" # Uses: 303
"\000\000\000\000\000\000\000\263" # Uses: 289
"\000\000\000\000\000\000\000\030" # Uses: 308
"\250\003" # Uses: 256
"\000\022" # Uses: 271
"\003\020\004\030" # Uses: 282
"\377\010" # Uses: 239
"\000\000\000\000\000\000\004\005" # Uses: 244
"\001\000\000\000\000\000\000E" # Uses: 256
"\000\000\000\000\000\000\000\012" # Uses: 241
"H\000\000\000\000\000\000\000" # Uses: 236
"\377\377\377\004" # Uses: 229
"\377\377\377\007" # Uses: 198
"\377\037\000\000" # Uses: 189
"\377\377\377\377\377\377\377(" # Uses: 211
"\000\000\000\015" # Uses: 175
"\035\000\000\000\000\000\000\000" # Uses: 158
"\001\0001\222" # Uses: 179
"\011\000\000\000\000\000\000\000" # Uses: 147
"\022\000\000\000" # Uses: 166
"c\000\000\000\000\000\000\000" # Uses: 137
"\366\000" # Uses: 167
"\002\356" # Uses: 147
"\311\007" # Uses: 130
"\343\026\000\000" # Uses: 134
"\3161\000\000" # Uses: 139
"\352\027\000\000" # Uses: 135
"\326\015" # Uses: 107
"\026\000\000\000\000\000\000\000" # Uses: 115
"\001\000\000\000\000\000\0009" # Uses: 72
"#$" # Uses: 31
"\023)\000\000\000\000\000\000" # Uses: 10
"\3459" # Uses: 4
"\377\377\377\305" # Uses: 7
"\000\000\000K" # Uses: 1
###### End of recommended dictionary. ######
Done 3081234 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.nM3tbJb68i corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.kJe6mqNsrT corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#12927314	REDUCE cov: 134 ft: 569 corp: 147/11288b lim: 4096 exec/s: 137524 rss: 43Mb L: 280/1740 MS: 4 ChangeASCIIInt-EraseBytes-ChangeASCIIInt-InsertRepeatedBytes-
#12951035	REDUCE cov: 134 ft: 569 corp: 147/11286b lim: 4096 exec/s: 137776 rss: 43Mb L: 159/1740 MS: 1 EraseBytes-
#13023516	REDUCE cov: 134 ft: 569 corp: 147/11285b lim: 4096 exec/s: 137089 rss: 43Mb L: 18/1740 MS: 1 EraseBytes-
#13106590	REDUCE cov: 134 ft: 569 corp: 147/11284b lim: 4096 exec/s: 136526 rss: 43Mb L: 72/1740 MS: 4 ChangeBinInt-EraseBytes-ShuffleBytes-CopyPart-
#13248839	REDUCE cov: 134 ft: 569 corp: 147/11283b lim: 4096 exec/s: 136585 rss: 43Mb L: 279/1740 MS: 4 CopyPart-PersAutoDict-CrossOver-EraseBytes- DE: "\001\375"-
#13426119	REDUCE cov: 134 ft: 569 corp: 147/11263b lim: 4096 exec/s: 137001 rss: 43Mb L: 173/1740 MS: 5 InsertByte-ChangeBit-ChangeBinInt-ChangeBinInt-EraseBytes-
#13436771	REDUCE cov: 134 ft: 569 corp: 147/11261b lim: 4096 exec/s: 137109 rss: 43Mb L: 270/1740 MS: 2 InsertRepeatedBytes-EraseBytes-
#13671895	REDUCE cov: 134 ft: 569 corp: 147/11252b lim: 4096 exec/s: 136718 rss: 43Mb L: 319/1740 MS: 4 InsertByte-ChangeBit-CopyPart-EraseBytes-
#13800666	REDUCE cov: 134 ft: 569 corp: 147/11251b lim: 4096 exec/s: 138006 rss: 43Mb L: 8/1740 MS: 1 EraseBytes-
#14196573	REDUCE cov: 134 ft: 569 corp: 147/11250b lim: 4096 exec/s: 137830 rss: 43Mb L: 7/1740 MS: 2 ChangeByte-EraseBytes-
#14469966	REDUCE cov: 134 ft: 569 corp: 147/11214b lim: 4096 exec/s: 137809 rss: 43Mb L: 1704/1704 MS: 3 InsertRepeatedBytes-EraseBytes-CopyPart-
#14489832	REDUCE cov: 134 ft: 569 corp: 147/11213b lim: 4096 exec/s: 137998 rss: 43Mb L: 70/1704 MS: 1 EraseBytes-
#14530773	REDUCE cov: 134 ft: 569 corp: 147/11212b lim: 4096 exec/s: 137082 rss: 43Mb L: 269/1704 MS: 1 EraseBytes-
#14559195	REDUCE cov: 134 ft: 569 corp: 147/11211b lim: 4096 exec/s: 137350 rss: 43Mb L: 268/1704 MS: 2 ChangeASCIIInt-EraseBytes-
#14620142	REDUCE cov: 134 ft: 571 corp: 148/12858b lim: 4096 exec/s: 137925 rss: 43Mb L: 1647/1704 MS: 2 CopyPart-CopyPart-
#14640568	REDUCE cov: 134 ft: 571 corp: 148/12852b lim: 4096 exec/s: 138118 rss: 43Mb L: 167/1704 MS: 1 EraseBytes-
#14650633	NEW    cov: 134 ft: 572 corp: 149/15324b lim: 4096 exec/s: 138213 rss: 43Mb L: 2472/2472 MS: 5 ChangeBit-CopyPart-ChangeByte-PersAutoDict-CopyPart- DE: "\000\000\000\000\000\000\000\216"-
#15004679	REDUCE cov: 134 ft: 572 corp: 149/15248b lim: 4096 exec/s: 137657 rss: 43Mb L: 2396/2396 MS: 1 EraseBytes-
#15027497	REDUCE cov: 134 ft: 572 corp: 149/15243b lim: 4096 exec/s: 137866 rss: 43Mb L: 1642/2396 MS: 3 CrossOver-EraseBytes-PersAutoDict- DE: "\006\377\377\377\377\377\377\377"-
#15064687	REDUCE cov: 134 ft: 572 corp: 149/15128b lim: 4096 exec/s: 138208 rss: 43Mb L: 2281/2281 MS: 5 ChangeBinInt-ChangeByte-ChangeBinInt-ChangeByte-EraseBytes-
#15476632	REDUCE cov: 134 ft: 572 corp: 149/15125b lim: 4096 exec/s: 138184 rss: 43Mb L: 1639/2281 MS: 5 CopyPart-CrossOver-InsertByte-EraseBytes-CopyPart-
#15746929	REDUCE cov: 134 ft: 572 corp: 149/15124b lim: 4096 exec/s: 138130 rss: 43Mb L: 45/2281 MS: 2 ChangeBit-EraseBytes-
#15757557	REDUCE cov: 134 ft: 572 corp: 149/15119b lim: 4096 exec/s: 138224 rss: 43Mb L: 2276/2276 MS: 3 ChangeBinInt-CMP-EraseBytes- DE: "Q\000\000\000"-
#15823667	REDUCE cov: 134 ft: 572 corp: 149/15118b lim: 4096 exec/s: 137597 rss: 43Mb L: 278/2276 MS: 5 CrossOver-EraseBytes-PersAutoDict-CopyPart-InsertRepeatedBytes- DE: ":\000"-
#15857344	REDUCE cov: 134 ft: 572 corp: 149/15116b lim: 4096 exec/s: 137889 rss: 43Mb L: 8/2276 MS: 2 CrossOver-EraseBytes-
#15950658	REDUCE cov: 134 ft: 572 corp: 149/15106b lim: 4096 exec/s: 137505 rss: 43Mb L: 1629/2276 MS: 4 ChangeBinInt-InsertByte-InsertByte-EraseBytes-
#15985283	REDUCE cov: 134 ft: 572 corp: 149/15089b lim: 4096 exec/s: 137804 rss: 43Mb L: 1612/2276 MS: 5 InsertRepeatedBytes-CrossOver-ShuffleBytes-ChangeBit-EraseBytes-
#15996237	REDUCE cov: 134 ft: 572 corp: 149/15087b lim: 4096 exec/s: 137898 rss: 43Mb L: 266/2276 MS: 4 ChangeBit-ChangeByte-ChangeByte-EraseBytes-
#16090386	REDUCE cov: 134 ft: 572 corp: 149/15073b lim: 4096 exec/s: 137524 rss: 43Mb L: 1690/2276 MS: 4 CopyPart-PersAutoDict-ChangeBit-EraseBytes- DE: "\001\000\000\000"-
#16168390	REDUCE cov: 134 ft: 572 corp: 149/15068b lim: 4096 exec/s: 138191 rss: 43Mb L: 1607/2276 MS: 4 EraseBytes-ChangeBinInt-CopyPart-PersAutoDict- DE: "\000\000\000\017"-
#16236859	REDUCE cov: 134 ft: 572 corp: 149/15048b lim: 4096 exec/s: 137600 rss: 43Mb L: 2256/2256 MS: 4 ChangeBit-ShuffleBytes-ShuffleBytes-EraseBytes-
#16330305	REDUCE cov: 134 ft: 572 corp: 149/15047b lim: 4096 exec/s: 137229 rss: 43Mb L: 318/2256 MS: 1 EraseBytes-
#16577510	DONE   cov: 134 ft: 572 corp: 149/15047b lim: 4096 exec/s: 137004 rss: 43Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 39015
"\001\000" # Uses: 38285
"\001\004" # Uses: 38470
"\036\000\000\000\000\000\000\000" # Uses: 36485
"\000\000\000\000" # Uses: 38224
"\377\377\377\377" # Uses: 38057
"\377\377" # Uses: 38148
"\001\006" # Uses: 38688
"\377\377\377\377\377\377\377\377" # Uses: 36467
"\001\000\000\000\000\000\000\036" # Uses: 36406
"\000\000\000\000\000\000\000\010" # Uses: 36582
"\000\032" # Uses: 38190
"\031\000" # Uses: 38462
"\003\000\000\000\000\000\000\000" # Uses: 36434
"\001\000\000\000\000\000\000\001" # Uses: 36164
"\002\000\000\000\000\000\000\000" # Uses: 36477
"\034\000" # Uses: 38346
"%\000\000\000\000\000\000\000" # Uses: 36316
"\000\005" # Uses: 38440
"\377\377\377\377\377\377?\000" # Uses: 36312
"\000\000\000\017" # Uses: 37708
"\001\003" # Uses: 37991
"\007\377\377\377\377\377\377\377" # Uses: 36070
"\377\013" # Uses: 37825
"\0016" # Uses: 37501
"\003\000" # Uses: 37634
"\217\000" # Uses: 37482
"\000\000\001X" # Uses: 36812
"\377\377\377\014" # Uses: 36805
"\377\377\377\232" # Uses: 33578
"\000\000\000\000\000\000\000\000" # Uses: 31750
"\000\000\000\000\000\000\000\216" # Uses: 31697
"\001\375" # Uses: 33763
":\000" # Uses: 33118
"\004\000" # Uses: 32398
"\024\016\000\000\000\000\000\000" # Uses: 26756
"\006\377\377\377\377\377\377\377" # Uses: 25507
"\001\000\000\000" # Uses: 23662
"\271\000" # Uses: 22542
"\000\000\000\001" # Uses: 21900
"\000\000\000\000\000\000\000\252" # Uses: 20665
"\002\000" # Uses: 21451
"\243\004\000\000\000\000\000\000" # Uses: 11050
"Q\000\000\000" # Uses: 1643
###### End of recommended dictionary. ######
Done 16577510 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.kJe6mqNsrT corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.aSvt4lqm7p corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"\007\000\000\000\000\000\000\000" # Uses: 371
"t-" # Uses: 369
"\005\000" # Uses: 377
"4\001\000\000" # Uses: 359
"\001\005" # Uses: 352
"\001\225" # Uses: 366
"rC\303\310" # Uses: 358
"t-c" # Uses: 362
"\200\377\377\377" # Uses: 374
"set-cookhe" # Uses: 364
"\343\023\250(" # Uses: 333
"cet-cookhe" # Uses: 346
"protenransfer-" # Uses: 350
"set-co*okie" # Uses: 345
"lengah" # Uses: 307
"cotransferngth" # Uses: 297
"roding" # Uses: 331
"\377\377\377\377\377\377\000\260" # Uses: 281
"\000\000\000\012" # Uses: 296
"\376\377\377\377\377\377\377\177" # Uses: 301
"\000\000\000\004" # Uses: 290
"\002\000" # Uses: 280
"set-coo" # Uses: 289
"trodic" # Uses: 283
"r\000\000\000" # Uses: 277
"\377\377\377\275" # Uses: 268
"\377\016" # Uses: 279
"\377\006" # Uses: 220
"\251\252\252\252\252\252\252\012" # Uses: 255
"\001\002" # Uses: 253
"rogd" # Uses: 248
"\001\035" # Uses: 203
"location" # Uses: 215
"proxybasikie" # Uses: 223
"\020\000\000\000\000\000\000\000" # Uses: 217
"tding" # Uses: 219
"t-cooie" # Uses: 183
"-co" # Uses: 211
"zrod" # Uses: 183
"ed-coo" # Uses: 195
"len" # Uses: 217
"\377\377\377\001" # Uses: 181
"\377\377\377\367" # Uses: 183
"\001\000\000\000\000\000\000\025" # Uses: 153
"urodic" # Uses: 143
"tie" # Uses: 154
"urod" # Uses: 135
"\377\377\377\377\377\377\377\005" # Uses: 130
"pro" # Uses: 117
"rod" # Uses: 131
"\3774" # Uses: 114
"t-coong" # Uses: 108
"irng" # Uses: 117
"\000\017" # Uses: 101
"\224\355\343\014" # Uses: 91
"ng" # Uses: 97
"\0020" # Uses: 60
"st-ecooie" # Uses: 66
"scet-ooeki" # Uses: 59
"pte" # Uses: 50
"set-coo0100000e" # Uses: 50
"\377\377\377\377\377\377\001P" # Uses: 43
"tro-dig" # Uses: 48
"t-cooi" # Uses: 43
"\000\000\000\025" # Uses: 34
"\377\377\377\372" # Uses: 37
"tro-tie" # Uses: 34
"\000\000\000\000\000\000\000\027" # Uses: 42
"t-coon" # Uses: 21
"proxy-authenticatd" # Uses: 28
"req0irook" # Uses: 22
"tia" # Uses: 18
"book" # Uses: 17
"locati2n" # Uses: 8
"P\357tl" # Uses: 17
"loca&ion" # Uses: 15
"t-co" # Uses: 14
"ed-cook" # Uses: 11
###### End of recommended dictionary. ######
Done 1321747 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.aSvt4lqm7p corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.n3hbcS8omW corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377?" # Uses: 1614
"VUUUUUU\005" # Uses: 1476
"\007\031\264\005" # Uses: 1493
"\307\000\000\000" # Uses: 1480
"HTTP/2." # Uses: 1416
"\377\377\377\377\377\377\002\360" # Uses: 1379
"\377\377\377\377\377\377\377\004" # Uses: 1519
"se" # Uses: 1373
"httt\377" # Uses: 1419
"\377\377\377\377\377\377\377'" # Uses: 1339
"\002\222" # Uses: 1412
"HTTP/do" # Uses: 1346
"y=\350\366\374" # Uses: 1310
"sk" # Uses: 1348
"htt\001\\" # Uses: 1310
"baY=\344\366\374" # Uses: 1265
"h\377h\377M" # Uses: 1324
"32" # Uses: 1271
"3\001" # Uses: 1301
"\001\000\000\000\000\000\000B" # Uses: 1164
"/[\360\264" # Uses: 1235
"ore" # Uses: 1171
"\377\377\377\377\377\377\377\251" # Uses: 1160
"\377\377\377\377\377\377\377\020" # Uses: 1142
"\270\000\000\000\000\000\000\000" # Uses: 1186
"2n\377\377\377\377\377" # Uses: 1169
"\377\377\377\377\377\377\0026" # Uses: 1166
"\266C\363u" # Uses: 1158
"\316\000\000\000" # Uses: 1147
"\377\377\377\377\377\377\377\005" # Uses: 1139
"re" # Uses: 1117
"\331\001\000\000\000\000\000\000" # Uses: 1077
"?\000\000\000\000\000\000\000" # Uses: 1062
"%1 HTTP" # Uses: 1096
"TT=1 Moved" # Uses: 1088
"\000\000\000\036" # Uses: 1068
"@TTP/d" # Uses: 1016
"2neoeon" # Uses: 1041
"HTTP/0." # Uses: 1028
"htt\377\377\377\377\377\377/1.1\377\37712 301 Moved34\377\377\377\377\003p/56789w" # Uses: 911
"$\005\000\000\000\000\000\000" # Uses: 947
"+T=1 Moved" # Uses: 951
"htt\377\377\377\377\377\377\377\003p//\377\377\377\377\377\377\377\377\377\377\377\212/\377\377\377\377\377\377\377\377\377\377\377\377\277\377\377" # Uses: 868
"\001\000\000\000\000\000\000\000" # Uses: 894
"\377\377\377\377\377\377\377&" # Uses: 953
"\377\377\377\377\377\377\377\011" # Uses: 886
"5gm\005" # Uses: 843
"% HTTP" # Uses: 806
"HTTP/1*" # Uses: 740
"\014 L" # Uses: 750
"17" # Uses: 709
"-0-h::-0nt" # Uses: 682
"h=ttp://foo/bir HTTP/1.1 301 \226\220\305\337" # Uses: 653
"\377\377\377\177" # Uses: 665
"HTP/2." # Uses: 653
"\377\377\377\377\377\377\377\023" # Uses: 617
"\377\377\377\377\377\377\377\002" # Uses: 582
"http://foo/ba02r{e\374" # Uses: 542
"hut" # Uses: 514
"\377\377\377\377\377\377\377G" # Uses: 509
"http://fo\35520Encoding: chunked" # Uses: 470
"\001." # Uses: 493
"\011\000\000\000\000\000\000\000" # Uses: 422
"-1" # Uses: 344
"http://foo/baTP/1\35520Encoding: chunked" # Uses: 317
"00000" # Uses: 354
"H\2318\013" # Uses: 318
"*\000\000\000\000\000\000\000" # Uses: 272
"\377\377\377\377\377\377\377\025" # Uses: 266
"\2303e0 tH01Moved" # Uses: 252
"\377\377\377\377\377\377\377\262" # Uses: 187
"\2511" # Uses: 164
":2" # Uses: 108
"\377\377\377\012" # Uses: 42
"HTTP/1'" # Uses: 39
"\377\377\377\005" # Uses: 17
"\001\000\000\000" # Uses: 23
"-2" # Uses: 17
###### End of recommended dictionary. ######
Done 3287270 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.n3hbcS8omW corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.aKBpzGfu6A corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\002" # Uses: 1757
"\261\342\012\215" # Uses: 1752
"m\217\012<" # Uses: 1766
"\263\000\000\000\000\000\000\000" # Uses: 1577
"\001\000\000\000\000\000\0001" # Uses: 1717
",\000\000\000\000\000\000\000" # Uses: 1598
"\001\000\000\007" # Uses: 1612
"\025\015\241\252" # Uses: 1683
"\277\250Ww" # Uses: 1580
"\000\000\000\000\000\000\000\034" # Uses: 1535
"\223\305\315\006" # Uses: 1491
"\377\377\377\377\377\377\377\037" # Uses: 1407
"\377\377\377\377\377\377\377\373" # Uses: 1410
"\014.\252." # Uses: 1400
"\377\377\377\377\377\377\377\242" # Uses: 1387
"\377\377\377\377\377\377\377\177" # Uses: 1406
"\000\000\000\000\000\000\000\000" # Uses: 1357
"\377\377\377\021" # Uses: 1268
"\324X\313\356" # Uses: 1359
"\377\377\377\001" # Uses: 1279
"\007\000\000\000" # Uses: 1326
"\377\377\377\377\377\377\377S" # Uses: 1278
"\3062" # Uses: 1298
"\001\000" # Uses: 1229
"\011\000\000\000\000\000\000\000" # Uses: 1209
"\004\000\000\000\000\000\000\000" # Uses: 1106
"mYrb" # Uses: 1150
"\000\000\000\000\000\000\000\004" # Uses: 1114
"I\322&G" # Uses: 1108
"\377\377\377\377\377\377\377?" # Uses: 1145
"\000\000\000\000\000\000\000\020" # Uses: 1072
"6\002/h" # Uses: 1121
"0\355" # Uses: 1082
"\301\343\235\364" # Uses: 1055
"\216\012\342\261" # Uses: 980
"\377\377\377\377\377\377\002\216" # Uses: 1022
"M\333W\246" # Uses: 950
"\377\377\377\377\377\377\377\010" # Uses: 980
"\000\000\000\000\000\000\000\271" # Uses: 1010
"\377\377\377\377\377\377\0038" # Uses: 929
"\376\377\377\234" # Uses: 946
"\000\000\000\000\000\000\000]" # Uses: 829
"[\201'u" # Uses: 799
"\005UUUUUUU" # Uses: 809
"gt20OK" # Uses: 781
"\325\017" # Uses: 705
"\027X:l" # Uses: 723
"I\300\011\213" # Uses: 651
"\236\376\377\377" # Uses: 659
"\251\012\317\323" # Uses: 622
"\377\377\377\377\377\377\377\001" # Uses: 615
"\377\377\377\377\377\377\001\360" # Uses: 598
"p\000\000\000\000\000\000\000" # Uses: 569
"\233 2" # Uses: 537
"TUUUUUU\005" # Uses: 522
"\377\377\377\377\377\377\377\003" # Uses: 460
"-\241\333<" # Uses: 492
"\353\010\004\027" # Uses: 430
"100#Cnue\010" # Uses: 402
"\000\000\000\000\000\000\000-" # Uses: 400
"\355\344F\004" # Uses: 441
"\243\301\212v" # Uses: 385
"\205 2" # Uses: 421
"100 Con-i" # Uses: 342
"\003\000\000\000" # Uses: 390
"4\233" # Uses: 355
"7\001\037\003HTTP/1" # Uses: 332
"(\036\335L" # Uses: 338
"98" # Uses: 293
"\232\245\372s" # Uses: 272
"\001\000\000\000\000\000\000\006" # Uses: 261
"\362\204\273=\000\000\000\000" # Uses: 241
"\224\256\022\012" # Uses: 192
"\271\301*\263" # Uses: 197
"91" # Uses: 129
"\3771" # Uses: 126
"\353\226Y\212" # Uses: 100
"\376\377\376\216" # Uses: 45
###### End of recommended dictionary. ######
Done 1987469 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.aKBpzGfu6A corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.wN61bweQIr corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\000" # Uses: 48274
"7\000\000\000\000\000\000\000" # Uses: 47600
"(\000\000\000\000\000\000\000" # Uses: 48070
"\012\000\000\000\000\000\000\000" # Uses: 48018
"\000\000\000\000\000\000\000\010" # Uses: 47503
"\000\000\000\000\000\000\000\006" # Uses: 47684
"-\000\000\000\000\000\000\000" # Uses: 47902
"\000\000\000\000\000\000\000\001" # Uses: 47740
"K\000\000\000\000\000\000\000" # Uses: 47665
"\001\000\000\000\000\003\221b" # Uses: 47261
"{\016\000\000\000\000\000\000" # Uses: 47485
"\001\000\000\000\000\000\000\033" # Uses: 47067
"chromium.oR7" # Uses: 46488
"\000\000\000\375" # Uses: 47314
"orchmium\003or7" # Uses: 46370
"s\000\000\000\000\000\000\000" # Uses: 46252
"\010\000\000\000\000\000\000\000" # Uses: 46462
"\001\000\000\000\000\000\000t" # Uses: 46601
"\000o" # Uses: 46604
"\366\377\377\377" # Uses: 46868
"chromium.orR" # Uses: 45434
"\376\377\377\377" # Uses: 46524
"\017\000\000\000" # Uses: 46646
"chromiu\000\000\000/7" # Uses: 45531
"\031\000\000\000\000\000\000\000" # Uses: 45982
"\221\377\377\377" # Uses: 46027
"\001&" # Uses: 45912
"chromaum.org" # Uses: 45262
"chromium\003or7" # Uses: 45170
"chromium.org" # Uses: 45344
"\000\000\000\000\000\000\000\004" # Uses: 45362
"chromium\003or\000" # Uses: 44866
"\377\377\377\003" # Uses: 45712
"&\000" # Uses: 45453
"\000\000\000\000\000\000\000\002" # Uses: 45301
"\333\377\377\377" # Uses: 44922
"chromium.o%g" # Uses: 44074
"\000+" # Uses: 45218
"\017\000\000\000\000\000\000\000" # Uses: 44899
"\377\377\377\356" # Uses: 45191
"\023\000" # Uses: 45118
"\000\000\000\014" # Uses: 44308
"[\203\001\000\000\000\000\000" # Uses: 44121
"\000\000\000\000\000\000\000\377" # Uses: 43601
"c\255Romium\003gr7" # Uses: 42629
"c\255Romium\003or7" # Uses: 42933
"chr\201mium.org" # Uses: 42728
"chromgum\003or7" # Uses: 42714
"\000\000\000\377" # Uses: 43758
"\000&" # Uses: 43133
"\376\377\377\370" # Uses: 43341
"\005\000" # Uses: 42637
"\302\377\377\377" # Uses: 42504
"?\000" # Uses: 42519
"chromi.m\003or7" # Uses: 41967
"\377\377\377\377\377\377\377\004" # Uses: 41801
"\001\000\000&" # Uses: 42396
"\350\377\377\377" # Uses: 42522
"\003\000\000\000" # Uses: 41930
"\377\377\377\377\377\377\377\377" # Uses: 41741
"\026\262\001\000\000\000\000\000" # Uses: 41484
"chromium.orc" # Uses: 40274
"\001\000\000\000\000\000\000>" # Uses: 39428
"chromYum.org" # Uses: 38742
"o\000\000\000" # Uses: 38729
"\011\000\000\000" # Uses: 38195
"M\000\000\000" # Uses: 38155
"\001A" # Uses: 37946
"chromiumCor7" # Uses: 36363
"\000\000\000\000\000\000\000\011" # Uses: 36091
"\315\377\377\377" # Uses: 33564
"\000\000\000\316" # Uses: 30648
"\000\000\000\007" # Uses: 30278
"\377\377\377\344" # Uses: 28224
"\001\025" # Uses: 25585
"f\357o" # Uses: 19092
"hell(" # Uses: 19376
"bqr" # Uses: 15602
###### End of recommended dictionary. ######
Done 43880174 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.wN61bweQIr corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.QiDJBL5tul corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 122
```
"Seq" # Uses: 1941
"ll" # Uses: 1894
"\000\000\000\000\000\000\000\005" # Uses: 1850
"y*e" # Uses: 1885
"\377\377\377\376" # Uses: 1838
"\001\000\000\000\000\000\000/" # Uses: 1781
"\013\000\000\000" # Uses: 1871
"\000\000\000\000\000\000\000\013" # Uses: 1775
"bo" # Uses: 1873
"\347\002\000\000" # Uses: 1814
"\001\000\000M" # Uses: 1834
"(\000\000\000" # Uses: 1760
"\377\177" # Uses: 1782
"\000\000\000Z" # Uses: 1755
"\377\377\377\377\377\377\377/" # Uses: 1651
"\001\000\000\000\000\000\000\024" # Uses: 1595
"\000\000\000\000\000\000\0004" # Uses: 1592
"$Versio" # Uses: 1593
"\377\377\377\007" # Uses: 1652
"mSb1" # Uses: 1759
">\000\000\000\000\000\000\000" # Uses: 1642
"bovol" # Uses: 1680
"=\000\000\000\000\000\000\000" # Uses: 1565
"mSbdr" # Uses: 1695
"SV85" # Uses: 1640
"SV85, 9" # Uses: 1611
"si/" # Uses: 1612
"m$" # Uses: 1560
"Vers!iotasden" # Uses: 1420
"\001\000\000\000\000\000\000\002" # Uses: 1566
"\312\314\314\014" # Uses: 1606
"ou" # Uses: 1694
"\006\000\000\000\000\000\000\000" # Uses: 1453
"\377\377\377\335" # Uses: 1608
"Con" # Uses: 1519
"\001\000\000e" # Uses: 1422
"mSbe" # Uses: 1489
"\030\001\000\000" # Uses: 1474
"\001\000\000\000\000\000\000\030" # Uses: 1380
"ypp" # Uses: 1447
"Seque" # Uses: 1440
"?ull" # Uses: 1443
"y:og" # Uses: 1374
"!\000\000\000\000\000\000\000" # Uses: 1294
"\315\000\000\000" # Uses: 1375
"Sbdr" # Uses: 1393
"nul" # Uses: 1358
"VeT8ersion" # Uses: 1210
"\370\377\377\377\377\377\377\177" # Uses: 1262
"m111" # Uses: 1287
"mSl" # Uses: 1218
"bovo" # Uses: 1183
"\374\377\377\377\377\377\377\377" # Uses: 1116
"[dr" # Uses: 1106
"\000\000\001\010" # Uses: 1119
"k\364\001\000" # Uses: 1186
"SVersio" # Uses: 1124
"\377\377\234]" # Uses: 1010
"V4e" # Uses: 1075
"\000\000\002\032" # Uses: 1024
"tast;" # Uses: 1033
"numbe" # Uses: 894
"SVersi" # Uses: 973
"\204\001\000\000\000\000\000\000" # Uses: 911
"G\000\000\000" # Uses: 959
"\377\377\377\377\377\377\000\025" # Uses: 865
"\033\000\000\000\000\000\000\000" # Uses: 799
"\377\377\377\377\377\377\377'" # Uses: 753
"l]lr" # Uses: 749
"?5ll" # Uses: 700
"\001\000\000\011" # Uses: 698
"x5" # Uses: 649
"Saqu" # Uses: 588
"\377\377\000\226" # Uses: 585
"Versi" # Uses: 525
"oull" # Uses: 453
"\001\000\000\000\000\000\000\016" # Uses: 378
"eqp" # Uses: 76
###### End of recommended dictionary. ######
Done 5743922 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.QiDJBL5tul corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.7xVbmfJBLh corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#825286	REDUCE cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 45849 rss: 42Mb L: 97/1600 MS: 2 ChangeByte-EraseBytes-
#828398	REDUCE cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 46022 rss: 42Mb L: 97/1600 MS: 2 ChangeBinInt-EraseBytes-
#859860	REDUCE cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 45255 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#862949	REDUCE cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 45418 rss: 42Mb L: 96/1600 MS: 4 PersAutoDict-CrossOver-CMP-EraseBytes- DE: "\377\377\377\377\377\377\377\013"-"\037\000\000\000\000\000\000\000"-
#1048576	pulse  cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 43690 rss: 42Mb
#1597417	REDUCE cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 39935 rss: 42Mb L: 704/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000"-
#2097152	pulse  cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 38836 rss: 42Mb
#2284997	REDUCE cov: 187 ft: 585 corp: 99/22Kb lim: 4096 exec/s: 38728 rss: 42Mb L: 1185/1600 MS: 5 CopyPart-CrossOver-ChangeBinInt-ChangeByte-EraseBytes-
#2609096	NEW    cov: 187 ft: 587 corp: 100/23Kb lim: 4096 exec/s: 38369 rss: 42Mb L: 681/1600 MS: 4 InsertRepeatedBytes-ChangeBit-CrossOver-ChangeBit-
#2625664	REDUCE cov: 187 ft: 587 corp: 100/23Kb lim: 4096 exec/s: 38053 rss: 42Mb L: 670/1600 MS: 3 CopyPart-PersAutoDict-EraseBytes- DE: "\377\377"-
#2655068	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 38479 rss: 42Mb L: 1459/1600 MS: 4 CrossOver-ChangeBit-CrossOver-CopyPart-
#2660828	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 38011 rss: 42Mb L: 1085/1600 MS: 5 ChangeBinInt-ChangeBinInt-InsertByte-ChangeBinInt-EraseBytes-
#2683944	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 38342 rss: 42Mb L: 1020/1600 MS: 1 EraseBytes-
#2707583	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 38134 rss: 42Mb L: 995/1600 MS: 4 PersAutoDict-ChangeASCIIInt-ChangeASCIIInt-EraseBytes- DE: "\000\000\000\001"-
#2816133	REDUCE cov: 187 ft: 589 corp: 101/23Kb lim: 4096 exec/s: 38055 rss: 42Mb L: 909/1600 MS: 5 ChangeByte-InsertByte-CrossOver-CrossOver-EraseBytes-
#2817487	REDUCE cov: 187 ft: 589 corp: 101/23Kb lim: 4096 exec/s: 38074 rss: 42Mb L: 652/1600 MS: 4 ChangeBit-InsertByte-ChangeBinInt-EraseBytes-
#2864362	REDUCE cov: 187 ft: 589 corp: 101/23Kb lim: 4096 exec/s: 38191 rss: 42Mb L: 618/1600 MS: 5 CrossOver-EraseBytes-PersAutoDict-CMP-InsertRepeatedBytes- DE: "\377\377\377\377"-"\360\377\377\377"-
#2955274	REDUCE cov: 187 ft: 589 corp: 101/23Kb lim: 4096 exec/s: 37888 rss: 42Mb L: 836/1600 MS: 2 ChangeBit-EraseBytes-
#3017306	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 37716 rss: 42Mb L: 961/1600 MS: 2 InsertByte-CrossOver-
#3049349	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 38116 rss: 42Mb L: 605/1600 MS: 3 EraseBytes-PersAutoDict-CrossOver- DE: "\377\005"-
#3065626	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 37847 rss: 42Mb L: 828/1600 MS: 2 ChangeBit-CrossOver-
#3077004	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 37987 rss: 42Mb L: 607/1600 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#3078786	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 38009 rss: 42Mb L: 442/1600 MS: 2 ChangeByte-EraseBytes-
#3090401	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 37687 rss: 42Mb L: 348/1600 MS: 5 ChangeASCIIInt-ChangeBit-ShuffleBytes-InsertRepeatedBytes-EraseBytes-
#3096042	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 37756 rss: 42Mb L: 267/1600 MS: 1 EraseBytes-
#3099423	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 37797 rss: 42Mb L: 250/1600 MS: 1 EraseBytes-
#3100344	REDUCE cov: 187 ft: 590 corp: 102/24Kb lim: 4096 exec/s: 37809 rss: 42Mb L: 240/1600 MS: 1 EraseBytes-
#3138436	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37812 rss: 42Mb L: 121/1600 MS: 2 InsertByte-EraseBytes-
#3165816	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37688 rss: 42Mb L: 581/1600 MS: 5 ChangeBit-CopyPart-EraseBytes-InsertByte-InsertRepeatedBytes-
#3235048	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37616 rss: 42Mb L: 102/1600 MS: 2 ChangeByte-EraseBytes-
#3252314	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37817 rss: 42Mb L: 101/1600 MS: 1 EraseBytes-
#3619890	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37707 rss: 42Mb L: 834/1600 MS: 1 EraseBytes-
#3736153	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37361 rss: 42Mb L: 672/1600 MS: 3 CrossOver-InsertByte-EraseBytes-
#4188258	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37395 rss: 42Mb L: 99/1600 MS: 5 PersAutoDict-ShuffleBytes-ChangeBinInt-InsertRepeatedBytes-EraseBytes- DE: "\376\377\377\377\377\377\377\007"-
#4194304	pulse  cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37449 rss: 42Mb
#4346609	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37150 rss: 42Mb L: 832/1600 MS: 1 EraseBytes-
#4436275	REDUCE cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37279 rss: 42Mb L: 896/1600 MS: 1 CrossOver-
#4483710	DONE   cov: 187 ft: 590 corp: 102/23Kb lim: 4096 exec/s: 37055 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\010" # Uses: 10835
"\017\000\000\000\000\000\000\000" # Uses: 10809
"Auth" # Uses: 10793
"\001\000\000\020" # Uses: 10601
"\012\000\000\000\000\000\000\000" # Uses: 10811
"\000\000" # Uses: 10807
"\001\000" # Uses: 10916
"\001\000\000\000" # Uses: 10900
"\376\377\377\377\377\377\377\007" # Uses: 10738
"\377\377\377\377\377\377\377\000" # Uses: 10595
"\000\000\000\"\000\000\000\000" # Uses: 10759
"<\001\000\000\000\000\000\000" # Uses: 10661
"\005\000\000\000\000\000\000\000" # Uses: 10622
"\377\377\377\377" # Uses: 10620
"\007\000\000\000" # Uses: 10675
"\377\377\377\002" # Uses: 10799
"\000\000\000\000\000\000\000\033" # Uses: 10853
"\000\000\000\000" # Uses: 10757
"\372\377\377\377" # Uses: 10523
"\377\377\377\377\377\377\377\001" # Uses: 10687
"\021\000\000\000\000\000\000\000" # Uses: 10816
"\000\000\000\001" # Uses: 10535
"\376\377\377\377\377\377\377\377" # Uses: 10663
"\001\000\000\000\000\000\000\004" # Uses: 10587
"\377\377" # Uses: 10775
"\377\377\377\377\377\377\377\013" # Uses: 10350
"\005UUUUUUV" # Uses: 10393
"\213\000\000\000\000\000\000\000" # Uses: 10575
"\374\377\377\377" # Uses: 10564
"$\210c\245I*\000\000" # Uses: 10318
"\377\005" # Uses: 10142
"\000\000\000\000\000\000\000\004" # Uses: 10240
"vneG" # Uses: 10181
"\000\000\000\000\000\000\000\002" # Uses: 10022
"\003\000\000\000\000\000\000\000" # Uses: 9903
"\000\000\000\000\000\000\000\001" # Uses: 9755
"\020\000" # Uses: 9653
"\037\000\000\000\000\000\000\000" # Uses: 8230
"\360\377\377\377" # Uses: 3702
###### End of recommended dictionary. ######
Done 4483710 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.7xVbmfJBLh corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.EnqnnKrWmk corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 122
```
#5142049	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48971 rss: 42Mb L: 1797/3753 MS: 3 CopyPart-ChangeASCIIInt-EraseBytes-
#5152744	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 49073 rss: 42Mb L: 10/3753 MS: 5 CopyPart-ChangeBit-ChangeByte-EraseBytes-CrossOver-
#5176258	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48832 rss: 42Mb L: 1237/3753 MS: 4 EraseBytes-InsertRepeatedBytes-ChangeBinInt-CopyPart-
#5189865	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48960 rss: 42Mb L: 217/3753 MS: 2 InsertByte-EraseBytes-
#5193169	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48992 rss: 42Mb L: 1173/3753 MS: 4 ShuffleBytes-ChangeASCIIInt-EraseBytes-CopyPart-
#5223915	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48821 rss: 42Mb L: 131/3753 MS: 1 EraseBytes-
#5268879	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48785 rss: 42Mb L: 2747/3753 MS: 4 EraseBytes-PersAutoDict-ShuffleBytes-CopyPart- DE: "\000\000\000\000\000\000\000\007"-
#5306801	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48686 rss: 42Mb L: 231/3753 MS: 2 EraseBytes-InsertByte-
#5310309	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48718 rss: 42Mb L: 208/3753 MS: 3 ChangeByte-CMP-EraseBytes- DE: "+\006\001\004\001\202\332K/\001\014o36.36.36.36.36.36.36.36.36.36.36.36.36.36.36.36.36.3"-
#5337796	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48970 rss: 42Mb L: 650/3753 MS: 2 EraseBytes-InsertRepeatedBytes-
#5375433	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48867 rss: 42Mb L: 1764/3753 MS: 2 EraseBytes-CrossOver-
#5419094	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48820 rss: 42Mb L: 1129/3753 MS: 1 EraseBytes-
#5436191	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48974 rss: 42Mb L: 413/3753 MS: 2 CopyPart-EraseBytes-
#5456012	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48714 rss: 42Mb L: 861/3753 MS: 1 EraseBytes-
#5541168	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 49036 rss: 42Mb L: 775/3753 MS: 1 EraseBytes-
#5553159	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48711 rss: 42Mb L: 180/3753 MS: 1 EraseBytes-
#5561976	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48789 rss: 42Mb L: 151/3753 MS: 2 CopyPart-EraseBytes-
#5569532	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48855 rss: 42Mb L: 639/3753 MS: 1 EraseBytes-
#5575218	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48905 rss: 42Mb L: 410/3753 MS: 1 EraseBytes-
#5585260	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48993 rss: 42Mb L: 1716/3753 MS: 2 InsertRepeatedBytes-EraseBytes-
#5660696	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48799 rss: 42Mb L: 403/3753 MS: 1 EraseBytes-
#5722067	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48906 rss: 42Mb L: 130/3753 MS: 1 EraseBytes-
#5729504	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48970 rss: 42Mb L: 61/3753 MS: 2 EraseBytes-CopyPart-
#5732202	REDUCE cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48993 rss: 42Mb L: 32/3753 MS: 3 ChangeBinInt-ShuffleBytes-EraseBytes-
#5877847	DONE   cov: 435 ft: 696 corp: 132/24Kb lim: 4096 exec/s: 48577 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\027" # Uses: 12717
"\376\377\377\377\377\377\377\377" # Uses: 12074
"\035\000\000\000" # Uses: 12754
"\000\000\000\000\000\000\000\007" # Uses: 11792
"+\006\001\004\001\202\332K/\001\014\0201625" # Uses: 10751
".\000\000\000\000\000\000\000" # Uses: 11974
"\377\377\377\377\377\377\377\001" # Uses: 12221
"\377\377\377\377\377\377\377\005" # Uses: 11972
"\005\000" # Uses: 13078
"\001\000\000\000\000\000\000\001" # Uses: 11863
"\375\377\377\377" # Uses: 12330
"\377\377\377\272" # Uses: 12576
"1#0!\006\012+\006\001\004\001\202\332K/\001\014\0230" # Uses: 10272
"\002\000" # Uses: 12916
"K/\001\014\01158.9" # Uses: 11486
"\001\000" # Uses: 12644
"\010\000\000\000\000\000\000\000" # Uses: 11699
"\001\000\000\000\000\000\000\000" # Uses: 11553
"\000\000\000\000\000\000\002\355" # Uses: 11469
"\011\000\000\000" # Uses: 11934
"\370\377\377\377\377\377\377\177" # Uses: 11143
"43.16257.16256.0.100.1.0.0.59" # Uses: 9094
"\001\000\000\000\000\000\000k" # Uses: 11111
"\001\012" # Uses: 11927
"\021\000\000\000\000\000\000\000" # Uses: 10900
"\377\377\377\377\377\377\001V" # Uses: 10787
"\037\000" # Uses: 11609
"\001\000\000\000\000\000\000\023" # Uses: 10670
"\000\000\000\000\000\000\000\000" # Uses: 10666
"\377\377\377\377" # Uses: 10956
"119.119.119.119.119.0.45.0.0.0.0.0.0.0.32.57.214958009.0.0.0.0.0" # Uses: 7546
"\177\000" # Uses: 11183
"115" # Uses: 11074
"\001\000\001E" # Uses: 10411
"/\001\014\0301.10.719432448286391" # Uses: 8124
"\001t16.16.16.16.16.16.16.16.16.16.16.16.16.16.16.16.16.16.16.16.16" # Uses: 6847
"\030\000\000\000" # Uses: 9989
"1\0300\026\006\012+\006" # Uses: 8530
"\377\377\377\375" # Uses: 9015
"@\000\000\000\000\000\000\000" # Uses: 8266
"\011\000" # Uses: 8386
"\200\377\377\377\377\377\377\377" # Uses: 7691
"1236763934593.1.2027224563667.4397916487553.1.2027031625601.1.20" # Uses: 4830
"\376\377\377\377" # Uses: 6907
"50.89.513.96" # Uses: 6179
"\0340.112.7.112.112.112.14448.5" # Uses: 4839
"\200\000" # Uses: 5741
"\377\377\377\377\377\377\377\017" # Uses: 4385
"\000\000" # Uses: 4231
"\001\000\000\020" # Uses: 3638
"\336\015\000\000\000\000\000\000" # Uses: 1783
"+\006\001\004\001\202\332K/\001\014o36.36.36.36.36.36.36.36.36.36.36.36.36.36.36.36.36.3" # Uses: 681
###### End of recommended dictionary. ######
Done 5877847 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.EnqnnKrWmk corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.fN7xNXNz3k corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 121
```
"&xamLof" # Uses: 22588
"\000\000\000\023" # Uses: 22586
".xamRof" # Uses: 22472
"\020\000\000 " # Uses: 22572
"U\010\006" # Uses: 22586
"\014\000" # Uses: 22494
"U\022\006" # Uses: 22369
"U\023\006" # Uses: 22493
"\022\000\000\000" # Uses: 22397
"\354\004\006" # Uses: 22636
"z\000\000\000\000\000\000\000" # Uses: 22062
"U\004\010" # Uses: 22310
"\000\000\000\030" # Uses: 22181
"\004\000\000\000\000\000\000\000" # Uses: 22229
"\027\000\000@" # Uses: 22054
"\344\004\006" # Uses: 21865
"%\000\000\000\000\000\000\000" # Uses: 21567
"\030\000\000\000\000\000\000\000" # Uses: 22044
"U\004\026" # Uses: 21761
"\000\000" # Uses: 21765
"u*" # Uses: 21815
"\004\000" # Uses: 21735
"cali\000ornia" # Uses: 21514
"\011\000\000\000" # Uses: 21489
"\001\000\000\000\000\000\000\005" # Uses: 21348
"\012\000" # Uses: 21430
"\377\377\377\036" # Uses: 21057
"\001\006" # Uses: 20307
"0\007" # Uses: 20237
"\006\377\377\377\377\377\377\377" # Uses: 20399
"?\000\000\033" # Uses: 20204
"\237\000\000\000" # Uses: 20207
"jp" # Uses: 19983
"\017\000\000\000" # Uses: 20016
"U\004(" # Uses: 19649
"\004\000\000\200" # Uses: 19518
"\377\001" # Uses: 19320
"\"\000\000\000\000\000\000\000" # Uses: 19153
"\377\017" # Uses: 19173
"\307\004\006" # Uses: 19167
"\237\000\000\004" # Uses: 19048
"\000\000\375\320" # Uses: 19138
"\377\177" # Uses: 18767
"\022\000" # Uses: 18428
"\377\377\377\377\377\377\377\302" # Uses: 18232
"\027\000\000\300" # Uses: 18168
"us" # Uses: 18344
"\346\235\261\006\003s" # Uses: 17877
"\002\000\000\200" # Uses: 17799
"U\004\363" # Uses: 17484
"U\004\225" # Uses: 17182
"\0043333334" # Uses: 17182
"u+" # Uses: 16810
"mouiatu\004\010\014\012ca" # Uses: 16614
"\012\000\000\000\000\000\000\000" # Uses: 16295
"\301\000\000\032" # Uses: 16471
"\002\000\000\000\000\000\000\000" # Uses: 16180
"]*" # Uses: 15795
"\177\000\000\007" # Uses: 16082
"\025\000" # Uses: 15476
"\001\000\000\000\000\000\000$" # Uses: 15512
"\021\000\000\000" # Uses: 13745
"\000\016" # Uses: 14089
"cagifo\027\000\000\300" # Uses: 13324
"\000\000\000\000\000\000\000\003" # Uses: 13039
"\000\000\000\000\000\000\000\235" # Uses: 12833
"\021\000" # Uses: 12721
"\346\235\261\006om" # Uses: 10442
"\377\377\377\014" # Uses: 9257
"\377\377\377\012" # Uses: 8361
"\377\377\377\377\377\377\377'" # Uses: 8285
"\004\000\000\240" # Uses: 7590
"\000\000\000\000\000\000\000\010" # Uses: 7507
"A\000\000\000\000\000\000\000" # Uses: 5490
"\011\000\000\000\000\000\000\000" # Uses: 4776
"AS" # Uses: 4583
"\375\320" # Uses: 4243
"\377\377\377\377\377\377\377}" # Uses: 3842
###### End of recommended dictionary. ######
Done 39548689 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.fN7xNXNz3k corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.Rqcj2fFLG9 corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#16042997	REDUCE cov: 720 ft: 1863 corp: 645/143Kb lim: 4580 exec/s: 195646 rss: 42Mb L: 626/2092 MS: 3 EraseBytes-ChangeBit-PersAutoDict- DE: "[\002\000\000\000\000\000\000"-
#16536988	REDUCE cov: 720 ft: 1865 corp: 646/143Kb lim: 4580 exec/s: 192290 rss: 42Mb L: 453/2092 MS: 1 InsertRepeatedBytes-
#16541289	REDUCE cov: 720 ft: 1865 corp: 646/143Kb lim: 4580 exec/s: 192340 rss: 42Mb L: 383/2092 MS: 1 EraseBytes-
#16576105	REDUCE cov: 720 ft: 1865 corp: 646/143Kb lim: 4580 exec/s: 192745 rss: 42Mb L: 348/2092 MS: 1 EraseBytes-
#16641871	REDUCE cov: 720 ft: 1865 corp: 646/143Kb lim: 4580 exec/s: 193510 rss: 42Mb L: 334/2092 MS: 1 EraseBytes-
#16672882	REDUCE cov: 720 ft: 1865 corp: 646/143Kb lim: 4580 exec/s: 191642 rss: 42Mb L: 98/2092 MS: 1 EraseBytes-
#16777216	pulse  cov: 720 ft: 1865 corp: 646/143Kb lim: 4580 exec/s: 192841 rss: 42Mb
#16793473	REDUCE cov: 720 ft: 1865 corp: 646/143Kb lim: 4580 exec/s: 193028 rss: 42Mb L: 188/2092 MS: 1 EraseBytes-
#16866969	NEW    cov: 720 ft: 1866 corp: 647/144Kb lim: 4580 exec/s: 191670 rss: 42Mb L: 614/2092 MS: 1 CopyPart-
#17197391	NEW    cov: 720 ft: 1867 corp: 648/144Kb lim: 4580 exec/s: 191082 rss: 42Mb L: 99/2092 MS: 2 ChangeByte-CopyPart-
#17433224	REDUCE cov: 720 ft: 1867 corp: 648/144Kb lim: 4580 exec/s: 189491 rss: 42Mb L: 578/2092 MS: 3 InsertRepeatedBytes-EraseBytes-CMP- DE: "+\002\000\000\000\000\000\000"-
#17787198	REDUCE cov: 720 ft: 1867 corp: 648/144Kb lim: 4580 exec/s: 189225 rss: 42Mb L: 89/2092 MS: 4 InsertRepeatedBytes-ChangeASCIIInt-ChangeBinInt-EraseBytes-
#17829709	REDUCE cov: 720 ft: 1867 corp: 648/144Kb lim: 4580 exec/s: 189677 rss: 42Mb L: 74/2092 MS: 1 EraseBytes-
#17965120	REDUCE cov: 720 ft: 1867 corp: 648/144Kb lim: 4580 exec/s: 189106 rss: 42Mb L: 80/2092 MS: 1 EraseBytes-
#18283748	NEW    cov: 720 ft: 1868 corp: 649/144Kb lim: 4580 exec/s: 188492 rss: 42Mb L: 614/2092 MS: 3 ShuffleBytes-CrossOver-CrossOver-
#18410651	NEW    cov: 720 ft: 1869 corp: 650/145Kb lim: 4580 exec/s: 187863 rss: 42Mb L: 628/2092 MS: 3 CopyPart-ChangeByte-CopyPart-
#18422583	NEW    cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 187985 rss: 42Mb L: 614/2092 MS: 2 ChangeBit-CopyPart-
#18470076	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 188470 rss: 42Mb L: 578/2092 MS: 3 PersAutoDict-InsertByte-EraseBytes- DE: "+\002\000\000\000\000\000\000"-
#19289003	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 187271 rss: 42Mb L: 626/2092 MS: 2 EraseBytes-PersAutoDict- DE: "[\002\000\000\000\000\000\000"-
#19517337	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 185879 rss: 42Mb L: 606/2092 MS: 4 ChangeASCIIInt-ChangeBinInt-ChangeBit-EraseBytes-
#19668881	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 185555 rss: 42Mb L: 621/2092 MS: 4 InsertRepeatedBytes-InsertByte-EraseBytes-PersAutoDict- DE: "V\002\000\000\000\000\000\000"-
#19993969	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 185129 rss: 42Mb L: 596/2092 MS: 3 InsertByte-ChangeByte-EraseBytes-
#19998772	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 185173 rss: 42Mb L: 614/2092 MS: 3 EraseBytes-PersAutoDict-PersAutoDict- DE: "\000\000\000\000\000\000\000a"-"O\002\000\000\000\000\000\000"-
#20178395	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 185122 rss: 42Mb L: 31/2092 MS: 3 ChangeASCIIInt-EraseBytes-PersAutoDict- DE: "\010\000\000\000\000\000\000\000"-
#20323427	REDUCE cov: 720 ft: 1870 corp: 651/146Kb lim: 4580 exec/s: 184758 rss: 42Mb L: 39/2092 MS: 2 EraseBytes-ChangeBinInt-
#20504405	NEW    cov: 720 ft: 1873 corp: 652/146Kb lim: 4580 exec/s: 184724 rss: 42Mb L: 614/2092 MS: 3 CopyPart-ChangeBit-CopyPart-
#20586572	NEW    cov: 720 ft: 1874 corp: 653/147Kb lim: 4580 exec/s: 183808 rss: 42Mb L: 628/2092 MS: 2 CrossOver-CrossOver-
#21352394	NEW    cov: 720 ft: 1877 corp: 654/147Kb lim: 4580 exec/s: 182499 rss: 42Mb L: 55/2092 MS: 2 ChangeBit-CopyPart-
#21474342	REDUCE cov: 720 ft: 1877 corp: 654/147Kb lim: 4580 exec/s: 181985 rss: 42Mb L: 548/2092 MS: 3 EraseBytes-ShuffleBytes-PersAutoDict- DE: "\015\002\000\000\000\000\000\000"-
#21803698	REDUCE cov: 720 ft: 1877 corp: 654/147Kb lim: 4580 exec/s: 181697 rss: 42Mb L: 340/2092 MS: 1 EraseBytes-
#21864703	DONE   cov: 720 ft: 1877 corp: 654/147Kb lim: 4580 exec/s: 180700 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 62144
"PNCA" # Uses: 55328
"$;#<" # Uses: 54961
"\001\000\000\000\000\000\000\000" # Uses: 54475
"````" # Uses: 54509
"\025\000\000\000\000\000\000\000" # Uses: 54490
"QNCA" # Uses: 54708
"\000\000\000\000\000\000\000\002" # Uses: 54562
"\014ACN" # Uses: 54852
"\376\377\377\377" # Uses: 54752
"9ACQ" # Uses: 53349
"\000\000\000\000\000\000\000a" # Uses: 52614
")CFP" # Uses: 52069
"\377\377\377\377\377\377\377\377" # Uses: 51246
"\377\377\377\377\377\377\377\273" # Uses: 50880
"ONCA" # Uses: 51091
"\012\000\000\000\000\000\000\000" # Uses: 50819
"\011\000\000\000\000\000\000\000" # Uses: 50502
"\003.\003=" # Uses: 50602
"\376NC\026" # Uses: 50480
"\000\000\000\000\000\000\000\000" # Uses: 49527
"PNC\202" # Uses: 49426
"L\000\000\000\000\000\000\000" # Uses: 49372
"\004\000\000\000" # Uses: 47177
"\000\000\000\000\000\000\000\233" # Uses: 47528
"\000\000\000\000\000\000\000E" # Uses: 46445
"\370\000\204\000" # Uses: 45508
"K\000\000\000\000\000\000\000" # Uses: 44880
"\000\000\000\000\000\000\000\361" # Uses: 44968
"]\002\000\000\000\000\000\000" # Uses: 42336
"\013ACN" # Uses: 42602
"\177\377\377\377\377\377\377\377" # Uses: 41866
"\331\004\000\000\000\000\000\000" # Uses: 41359
"\001\000\000\000" # Uses: 41845
"O\002\000\000\000\000\000\000" # Uses: 40612
"\010\000\000\000\000\000\000\000" # Uses: 37934
"DCNP" # Uses: 37472
"V\002\000\000\000\000\000\000" # Uses: 35339
"\000\000\000\000\000\000\000\010" # Uses: 35158
"P\002\000\000\000\000\000\000" # Uses: 28851
"\000\000\000\000\000\000\000\022" # Uses: 26213
"\015\002\000\000\000\000\000\000" # Uses: 25278
"[\002\000\000\000\000\000\000" # Uses: 25144
"\002\000" # Uses: 19480
"\000\000\000\000\000\000\000\004" # Uses: 15075
"+\002\000\000\000\000\000\000" # Uses: 8935
###### End of recommended dictionary. ######
Done 21864703 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.Rqcj2fFLG9 corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.PgSg1dccis corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\004" # Uses: 4110
"\370\377\377\377\377\377\377\177" # Uses: 4238
"\015\000\000\000\000\000\000\000" # Uses: 4082
"\000\000\000\000\000\000\000\001" # Uses: 3962
"\000\000\000\000\000\000\000\034" # Uses: 3853
"\000\000\000\000\000\000\000\002" # Uses: 3927
"\315\000\000\000\000\000\000\000" # Uses: 3865
"\002\377\377\377\377\377\377\377" # Uses: 3917
"\000\000\000\000\000\000\000\020" # Uses: 3870
"\377\377\377\377\377\377\377\001" # Uses: 3731
"\030\000\000\000\000\000\000\000" # Uses: 3803
"\377\377\377\377\377\377\377\006" # Uses: 3801
"\007\000\000\000\000\000\000\000" # Uses: 3751
"\011\000\000\000\000\000\000\000" # Uses: 3529
"\177\377\377\377\377\377\377\377" # Uses: 3581
"TUUUUUUU" # Uses: 3482
"\376\377\377\377\377\377\377\007" # Uses: 3630
"\027\000\000\000\000\000\000\000" # Uses: 3451
"\000\000\000\000\000\000\000\006" # Uses: 3502
"!\000\000\000\000\000\000\000" # Uses: 3400
"\277\001\000\000\000\000\000\000" # Uses: 3610
"\017\000\000\000\000\000\000\000" # Uses: 3445
"\001\001\000\000\000\000\000\000" # Uses: 3290
"\000\000\000\000\000\000\000C" # Uses: 3245
"*\252\252\252\252\252\252\253" # Uses: 3443
"\001\000\000\000\000\000\000\004" # Uses: 3323
"\376\377\377\377\377\377\377\003" # Uses: 3345
"UUUUUUUU" # Uses: 3304
"S\000\000\000\000\000\000\000" # Uses: 3238
"\001\000\000\000\000\000\000\002" # Uses: 3152
"q.\004\000\000\000\000\000" # Uses: 3171
"\001\000\000\000\000\000\000\007" # Uses: 3186
")\252\252\252\252\252\252\253" # Uses: 3171
"\021\000\000\000\000\000\000\000" # Uses: 3096
"\023\000\000\000\000\000\000\000" # Uses: 3067
"\037\000\000\000\000\000\000\000" # Uses: 3074
"\000\000\000\000\000\000\000\012" # Uses: 3062
"\245\000\000\000\000\000\000\000" # Uses: 2938
"\376\377\377\377\377\377\377\377" # Uses: 3059
"\377\377\377\377\377\377\001\000" # Uses: 3018
"\377\000\000\000\000\000\000\000" # Uses: 2976
"\000\000\000\000\000\000\000\203" # Uses: 2914
"\000\000\000\000\000\000\0000" # Uses: 2884
"\377\377\377\377\377\377\000\035" # Uses: 2984
"\026\000\000\000\000\000\000\000" # Uses: 2957
"\001\000\000\000\000\000\000\025" # Uses: 2760
"M\000\000\000\000\000\000\000" # Uses: 2896
"\377\377\377\377\377\377\377\007" # Uses: 2803
"?\000\000\000\000\000\000\000" # Uses: 2769
"\024\000\000\000\000\000\000\000" # Uses: 2632
"\001\000\000\000\000\000 \000" # Uses: 2508
"\377\377\377\377\377\377\377J" # Uses: 2397
"\033\000\000\000\000\000\000\000" # Uses: 2442
"\001\000\000\000\000\000\000\005" # Uses: 2421
"\001\000\000\000\000\000\000j" # Uses: 2388
"\001\000\000\000\000\000\000\011" # Uses: 2176
">\000\000\000\000\000\000\000" # Uses: 2224
"\377\001\000\000\000\000\000\000" # Uses: 2199
"\000\000\000\000\000\000\000\014" # Uses: 1994
")\000\000\000\000\000\000\000" # Uses: 1940
"\000\000\000\000\000\000\000M" # Uses: 1691
"7\000\000\000\000\000\000\000" # Uses: 1655
"\000\000\000\000\000\000\000\005" # Uses: 1599
"\000\000\000\000\000\000\000-" # Uses: 1539
"\377\377\377\377\377\377\377\037" # Uses: 1496
"\377\377\377\377\377\377\377\016" # Uses: 1381
"\377\377\377\377\377\377\377\026" # Uses: 1236
"V\000\000\000\000\000\000\000" # Uses: 1108
"\\\000\000\000\000\000\000\000" # Uses: 928
"+\000\000\000\000\000\000\000" # Uses: 915
"\000\000\000\000\000\000\000\200" # Uses: 871
"\253\252\252\252\252\252\252*" # Uses: 769
"z\000\000\000\000\000\000\000" # Uses: 715
"\377\377\377\377\377\377\377\201" # Uses: 417
"t\000\000\000\000\000\000\000" # Uses: 60
"\377\377\377\377\377\377\377-" # Uses: 84
"\177\000\000\000\000\000\000\000" # Uses: 50
"\010\000\000\000\000\000\000\000" # Uses: 24
###### End of recommended dictionary. ######
Done 7892290 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.PgSg1dccis corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.Ybwb3cKr31 corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\376\377\377\374" # Uses: 2938
"\277\000\000\034" # Uses: 2861
"\003\000\000\000\000\000\000\000" # Uses: 2884
"\012\000\000\200" # Uses: 2774
"\000\000\000\000\000\000\000#" # Uses: 2746
"\377h" # Uses: 2803
" \000\000\020" # Uses: 2786
"0!0\011\006\005+\016\003\002\032\005\000\004\024uk-\360\221`\030z\226\303\377q\311\260f\225\224o\243\205" # Uses: 2703
"q\004\000\000" # Uses: 2853
"\377\377\377\005" # Uses: 2802
"\216\001\000\000" # Uses: 2682
"\001\000\000\000\000\000\000<" # Uses: 2604
"\002UUUUUUU" # Uses: 2583
":\010\000\000\000\000\000\000" # Uses: 2573
"\201\000\000\002" # Uses: 2552
"\027\000" # Uses: 2604
"\377\377\000\001" # Uses: 2548
"\276^\000\000\000\000\000\000" # Uses: 2502
"\200\000\000\033" # Uses: 2454
"2\007\000\000" # Uses: 2422
"\377\377\377\035" # Uses: 2334
"\001\263" # Uses: 2284
"\010\000\000\200" # Uses: 2242
"\000\000\000\000\000\000\000\016" # Uses: 2220
"\377\377\377\373" # Uses: 2234
"+\006\001" # Uses: 2248
"\000\000\000\357" # Uses: 2215
"\377\377\377\377\377\377\011Z" # Uses: 2237
"\206\000" # Uses: 2264
"\000\000\001\233" # Uses: 2103
"0!0\011\006\005+\016\003\002\032\005\000\004\024\227a*y\215ra(\014\220l[\211U\336\012 \303\307$" # Uses: 2116
"\377\377\377\377\377\377\001\257" # Uses: 2071
"\000\000\000\000\000\000\0019" # Uses: 2007
"\377\026" # Uses: 2030
"~\005" # Uses: 1994
"\030\000\000\000" # Uses: 1993
"\324\012\000\000\000\000\000\000" # Uses: 1847
"\304\003\000\000\000\000\000\000" # Uses: 1906
"\372\377\377\377" # Uses: 1843
"&\330s\220\260\242\335UaU\022\251\000Hg\005\302\260\023X" # Uses: 1933
"\376\377" # Uses: 1805
"\002\271" # Uses: 1843
"X:\022\000\000\000\000\000" # Uses: 1707
"\200\000\000\034" # Uses: 1730
"\000\000\000\000\000\000\003\346" # Uses: 1657
"\000\000\000\000\000\000\000\004" # Uses: 1636
"\005n" # Uses: 1579
"\377\377\377\377\377\377\004\305" # Uses: 1525
"\001\000\000\000\000\000\000\001" # Uses: 1459
"\227\006\000\000\000\000\000\000" # Uses: 1468
"\377\376" # Uses: 1532
"\035\000" # Uses: 1448
"\377\377\377\377\377\377\377\003" # Uses: 1402
"\377\013" # Uses: 1416
"\377\377\377\377\377\377\377\035" # Uses: 1414
"\373\377\377\377" # Uses: 1388
"\024\000\000\000\000\000\000\000" # Uses: 1312
"\021\000\000\000" # Uses: 1314
"\377\377\377\377\377\377\377." # Uses: 1206
"\022\000" # Uses: 1278
"\205\000\000\000\000\000\000\000" # Uses: 1246
"\017\000\000 " # Uses: 1247
"<\000\000\000\000\000\000\000" # Uses: 1135
"\012\000\000\000" # Uses: 1044
"hd" # Uses: 1037
"\377\377\377\377\377\377\004\023" # Uses: 927
"U\004\003" # Uses: 752
"\377\377\377\377\377\377\001\001" # Uses: 725
"\015\000\000\000\000\000\000\000" # Uses: 577
"*\011\360>\372s]3;\313\016\324\206\354\177\336\035oxd" # Uses: 523
"\377\377\377\377\377\377\015J" # Uses: 502
"D\233\034[1\306\351\231\011fR>I\303\367s\300$\033\012" # Uses: 352
"\020\000\000\000\000\000\000\000" # Uses: 292
"UU\035" # Uses: 313
"\002\000" # Uses: 272
"\377\027" # Uses: 278
"\376\320" # Uses: 175
"U\257%" # Uses: 97
###### End of recommended dictionary. ######
Done 11201976 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.Ybwb3cKr31 corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.5NipfWtJF0 corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"D\000\000\000\000\000\000\000" # Uses: 15169
"U\035 " # Uses: 15368
"\377\377\377\377\377\377\377<" # Uses: 15070
"\377\377\377\000" # Uses: 15309
"+%\001" # Uses: 15307
"\241\000\000\000" # Uses: 15268
"\273\007\000\000\000\000\000\000" # Uses: 14917
"\000\000\000\000\000\000\000\022" # Uses: 15092
"Z\000\000\000\000\000\000\000" # Uses: 14900
"\000\000\000\000\000\000\000\023" # Uses: 14970
"\037\000\000\014" # Uses: 15566
"U\035\012" # Uses: 15270
"\000\000\000\375" # Uses: 15369
"\377\377\377\377\377\377\377\000" # Uses: 15038
"\001\200" # Uses: 15445
"\010\000\000\000\000\000\000\000" # Uses: 15107
"K\035\016" # Uses: 15295
"\001\000\000\000\000\000\000/" # Uses: 15090
"U\035\017" # Uses: 15324
"\001\000\000\001" # Uses: 15156
"\025\000\000\000" # Uses: 15353
"\031\000" # Uses: 15422
"\000\000\000\000" # Uses: 15317
"\001\000\000\000\000\000\000\"" # Uses: 15026
"1\000\000\340" # Uses: 15185
"\000\000\000\000\000\000\000\025" # Uses: 14904
"VUUUUUU\001" # Uses: 14798
"\001\000" # Uses: 15186
"\001\000\000\000\000\000\000\003" # Uses: 14733
"\252\252\252\252\252\252\252\002" # Uses: 14798
"\001\000\000\000" # Uses: 15247
"\001\000\000\000\000\000\000*" # Uses: 14762
"\000UUUUUUU" # Uses: 14867
" \000\000\020" # Uses: 14995
"\377\377" # Uses: 14832
"\011\000\000\000\000\000\000\000" # Uses: 14620
"\027\000" # Uses: 14905
"\002\000" # Uses: 14843
"\377\377\000\272" # Uses: 14381
"+\372\001" # Uses: 14253
"\020\000\000\000\000\000\000\000" # Uses: 13936
"\001\000\000\000\000\000\000\035" # Uses: 13982
"\000\000\000\000\000\000\000\000" # Uses: 14080
"\024\000" # Uses: 14519
"-\000\000\000\000\000\000\000" # Uses: 14066
"\326\377\377\377" # Uses: 14317
"U\035;" # Uses: 14154
"\014\000" # Uses: 14462
"W\000\000\000\000\000\000\000" # Uses: 13756
"\033\000\000@" # Uses: 13942
"\006\000\000\000\000\000\000\000" # Uses: 13588
"`\035#" # Uses: 13741
"\377\377\377\353" # Uses: 13352
"\201\000\000\010" # Uses: 13228
"\013\000\000 " # Uses: 13424
"\001\000\000\200" # Uses: 13563
"\377\377\377\006" # Uses: 13153
"\177\377\377\377\377\377\377\370" # Uses: 13051
"\000\000\000\000\000\000\005U" # Uses: 12635
"\001\020" # Uses: 12981
"\026\000\000\000" # Uses: 12796
"\377\377\377\373" # Uses: 12466
"+\006\004" # Uses: 11744
"\334\247\015;\000\000\000\000" # Uses: 11276
"\000\000\000\374" # Uses: 11105
"\000\013" # Uses: 10253
"\003\000\000\000" # Uses: 9765
"\004\000" # Uses: 8881
"\177\000\000\006" # Uses: 8440
"\000\000" # Uses: 7693
"\000\000\000\000\000\000\000&" # Uses: 6886
"U\035c" # Uses: 6831
"\377\377\377\177" # Uses: 6335
"\001\005" # Uses: 4392
"\000\000\000\006" # Uses: 4086
"!\035#" # Uses: 1650
"\337\000\000\003" # Uses: 1623
"\177\000\000\000" # Uses: 338
###### End of recommended dictionary. ######
Done 22627728 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.5NipfWtJF0 corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.87TKK1G9ar corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377" # Uses: 14845
"\001\000\375\320" # Uses: 14900
"\320\375" # Uses: 14918
"\037\000\000\022" # Uses: 14656
"\200\000\000\000" # Uses: 14996
"\001\000\000\000\000\000\000\014" # Uses: 14708
"J\000" # Uses: 14836
"\000\000\000\000\000\000\000\003" # Uses: 14668
"\021\000\000 " # Uses: 14710
"\000H" # Uses: 14878
"\000\000\000\000\000\000\0001" # Uses: 14691
"\000\000\375\320" # Uses: 14559
"\001\000\000E" # Uses: 14493
"\001\000\000\000\000\000\000\315" # Uses: 14407
"\251\252\252\252\252\252\252\012" # Uses: 14602
"\001\000\377\376" # Uses: 14527
"\001\000\000\217" # Uses: 14543
"\000\000\000k" # Uses: 14454
"\001\000\000\252" # Uses: 14529
"\377\377\377\377\377\377\000M" # Uses: 14444
"\230\000\000\000\000\000\000\000" # Uses: 14338
"\001\200" # Uses: 14602
"\376\377\377\377\377\377\377\377" # Uses: 14422
"#\000\000\000\000\000\000\000" # Uses: 14116
"\001\000\000\000\000\000\000\001" # Uses: 14068
"\025\000\000 " # Uses: 14278
"\011\000\000\000\000\000\000\000" # Uses: 14215
"0y\000\000" # Uses: 14172
"C\000\000\000" # Uses: 14379
"\001\000\000\000\000\000\000\002" # Uses: 14053
"\377\377\377\377" # Uses: 14029
"\377\377\377\030" # Uses: 14135
"\000\000\000\000\000\000\000\001" # Uses: 13849
"\001e" # Uses: 14210
">\000\000\000\000\000\000\000" # Uses: 13952
"\022\000" # Uses: 14109
"FF" # Uses: 14003
"\010\000" # Uses: 14003
"\001\000\000\000\000\000\000\004" # Uses: 13809
"\035\000\000\000" # Uses: 14003
"\377\377\377X" # Uses: 13794
"\377\377\377\377\377\377\377\003" # Uses: 13846
"\000\000\000\000\000\000\000\010" # Uses: 14032
"\314\000\000\000" # Uses: 13960
"\0043333333" # Uses: 13750
"J\000\000\000\000\000\000\000" # Uses: 13562
"-\332" # Uses: 13912
"f\000\000\000" # Uses: 13850
"UUUUUUU\005" # Uses: 13435
"\004\000\000\000\000\000\000\000" # Uses: 13471
"\001\000\000\200" # Uses: 13396
"\000\000\000\000\000\000\001\000" # Uses: 13182
"J\000\000\000" # Uses: 13230
"\377\377\377\377\377\377\377\034" # Uses: 13329
"s\001\000\000\000\000\000\000" # Uses: 13168
"\001\000\000\000\000\000\000\012" # Uses: 13158
"\000\000" # Uses: 13028
"o\000c\000" # Uses: 12105
"\377\017" # Uses: 11798
"\376\377\377\377" # Uses: 12097
"\020\000\000 " # Uses: 11923
"\037\000\000\020" # Uses: 11333
"\001\000\000\000\000\000\001\251" # Uses: 11096
"L\000\000\000" # Uses: 11055
"\346\000\000\000\000\000\000\000" # Uses: 10889
"\001\000\000\000\000\000\000!" # Uses: 10806
"\001\000" # Uses: 10897
"\014\000\000\000" # Uses: 10633
"\034\000\000\000\000\000\000\000" # Uses: 10143
"\377\377\377\377\377\377\3772" # Uses: 9446
"\024\000" # Uses: 9000
"\177\377\377\377\377\377\377\370" # Uses: 8503
"\000\000\000\000\000\000\000\023" # Uses: 8266
"\001\000\000\000\000\000\000g" # Uses: 7654
"\377\022" # Uses: 7041
"\317\375\000\000" # Uses: 6403
"\377\377\377S" # Uses: 5438
"\003\000" # Uses: 161
###### End of recommended dictionary. ######
Done 14994654 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.87TKK1G9ar corpus/parse_name`
```

