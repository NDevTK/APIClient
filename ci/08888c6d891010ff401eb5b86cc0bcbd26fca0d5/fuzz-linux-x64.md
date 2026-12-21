# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 08888c6d891010ff401eb5b86cc0bcbd26fca0d5
run: https://github.com/NDevTK/APIClient/actions/runs/50894650135 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 22
```
  Downloaded camino v1.2.2
  Downloaded memchr v2.8.0
  Downloaded hashbrown v0.17.1
  Downloaded num_cpus v1.17.0
  Downloaded rayon v1.12.0
  Downloaded indexmap v2.14.0
  Downloaded zmij v1.0.21
  Downloaded rayon-core v1.13.0
  Downloaded serde_derive v1.0.228
  Downloaded current_platform v0.2.0
  Downloaded getrandom v0.4.2
  Downloaded clap v4.6.1
  Downloaded libc v0.2.186
  Downloaded quote v1.0.45
  Downloaded once_cell v1.21.4
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded crossbeam-epoch v0.9.18
  Downloaded toml_writer v1.1.1+spec-1.1.0
  Downloaded cargo-platform v0.3.3
  Downloaded either v1.16.0
  Downloaded linux-raw-sys v0.12.1
   Compiling serde_core v1.0.228
   Compiling proc-macro2 v1.0.106
   Compiling unicode-ident v1.0.24
   Compiling quote v1.0.45
   Compiling crossbeam-utils v0.8.21
   Compiling libc v0.2.186
   Compiling utf8parse v0.2.2
   Compiling zmij v1.0.21
   Compiling crossbeam-epoch v0.9.18
   Compiling anstyle-parse v1.0.0
   Compiling syn v2.0.117
   Compiling anstyle v1.0.14
   Compiling is_terminal_polyfill v1.70.2
   Compiling rayon-core v1.13.0
   Compiling thiserror v2.0.18
   Compiling anstyle-query v1.1.5
   Compiling serde_json v1.0.150
   Compiling serde v1.0.228
   Compiling getrandom v0.4.2
   Compiling rustix v1.1.4
   Compiling colorchoice v1.0.5
   Compiling camino v1.2.2
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling strsim v0.11.1
   Compiling semver v1.0.28
   Compiling heck v0.5.0
   Compiling cfg-if v1.0.4
   Compiling linux-raw-sys v0.12.1
   Compiling clap_lex v1.1.0
   Compiling winnow v1.0.3
   Compiling current_platform v0.2.0
   Compiling memchr v2.8.0
   Compiling anyhow v1.0.102
   Compiling itoa v1.0.18
   Compiling bitflags v2.11.1
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling clap_builder v4.6.0
   Compiling serde_spanned v1.1.1
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling either v1.16.0
   Compiling tempfile v3.27.0
   Compiling rayon v1.12.0
   Compiling clap v4.6.1
   Compiling toml v1.1.2+spec-1.1.0
   Compiling cargo_metadata v0.23.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 20.63s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.FQ8tMQLPQm corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 217
```
"\377\377\377\377\377\377\377\000" # Uses: 190
"\000\313" # Uses: 202
"\377\377\377\377" # Uses: 199
"\000\000\000\000\000\000\000\310" # Uses: 167
"\000\000\000\000\000\000\000\020" # Uses: 186
"\023\000\000\000" # Uses: 209
"\264\231\000\000" # Uses: 191
"\000\000\000\000\000\000\0029" # Uses: 157
"\351\377\007\000\000\000\000\000" # Uses: 163
"H\021\000\000\000\000\000\000" # Uses: 176
"\001\000\003\360" # Uses: 174
"\000\000\002F" # Uses: 139
"\357\377\377\377" # Uses: 128
"\001\000" # Uses: 161
"\377\021" # Uses: 138
"\345\002\000\000\000\000\000\000" # Uses: 157
"\377\377\377\377\377\377\013\014" # Uses: 153
"\000\000\000\006" # Uses: 151
"\016\000\000\000\000\000\000\000" # Uses: 148
"\021\000" # Uses: 136
";\000\000\000\000\000\000\000" # Uses: 144
"\001\374" # Uses: 146
"\213\001\000\000\000\000\000\000" # Uses: 140
"\000\000\000\000\000\000\000\004" # Uses: 126
"\000\000\004\000" # Uses: 122
"\000\000\000\000\000\000\000\356" # Uses: 146
"\000\000\000\000\000\000\000 " # Uses: 116
"\001\000\000\004" # Uses: 121
"\377\377" # Uses: 127
"\317\002" # Uses: 104
"l\011\000\000\000\000\000\000" # Uses: 104
"\377\377\377\377\377\377\377\007" # Uses: 133
"\377\003" # Uses: 124
"\003\000\000\000\000\000\000\000" # Uses: 106
"\372\000\000\000\000\000\000\000" # Uses: 127
"q\000\000\000\000\000\000\000" # Uses: 102
"\000\004" # Uses: 98
"?\000\000\000\000\000\000\000" # Uses: 81
"\377\377\377\377\377\377\000\000" # Uses: 101
"\000\000\000\000\000\000\000\257" # Uses: 100
"O\000\000\000\000\000\000\000" # Uses: 91
"\000\000\000\001" # Uses: 94
"\377\377\377\377\377\377\377\010" # Uses: 85
"\212\000\000\000\000\000\000\000" # Uses: 106
"\000\000\000\003" # Uses: 86
"\027\000\000\000" # Uses: 73
"\000\000\000\000\000\000\000*" # Uses: 93
" \000\000\000\000\000\000\000" # Uses: 79
"\017\377\377\377\377\377\377\377" # Uses: 59
"\377\377\377\377\377\377\377%" # Uses: 87
"\034\000\000\000\000\000\000\000" # Uses: 65
"\016\377\377\377\377\377\377\377" # Uses: 78
"\000\005" # Uses: 69
"\001\000\000\000\000\000\002v" # Uses: 71
"\017\000\000\000\000\000\000\000" # Uses: 58
"\002\000" # Uses: 54
"\377\377\377\357" # Uses: 80
"\010\000\000\000\000\000\000\000" # Uses: 82
"\003\320" # Uses: 57
"\337\377\377\377\377\377\377\377" # Uses: 66
"\321\002" # Uses: 50
"~\000\000\000\000\000\000\000" # Uses: 55
"\000\000\000\000\000\000\000\216" # Uses: 59
"\377\007\000\000" # Uses: 35
"\377\377\377\016" # Uses: 34
"\377\010" # Uses: 52
"\332X\212\000" # Uses: 40
"2\001\000\000\000\000\000\000" # Uses: 36
"\001D" # Uses: 26
"\353\377\377\377\377\377\377\377" # Uses: 29
"&\000" # Uses: 16
"\031\000\000\000" # Uses: 21
"\007\000" # Uses: 11
"\001\000\000\000\000\000\014\014" # Uses: 2
"\377\377\377\003" # Uses: 4
"\000\000\034\030" # Uses: 1
"\001\000\000\000\000\000\000\216" # Uses: 5
"\022\000\000\000\000\000\000\000" # Uses: 2
###### End of recommended dictionary. ######
Done 261645 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.FQ8tMQLPQm corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.LjsmfCpOpV corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\010" # Uses: 1603
"\023\000\000\000" # Uses: 1587
"\377\377" # Uses: 1635
"\000\000\000\012" # Uses: 1560
"\377\377\377\377\377\377\377d" # Uses: 1603
"\377\006" # Uses: 1630
"\377\377\377\374" # Uses: 1513
"U\035\011" # Uses: 1541
"\011\000" # Uses: 1514
"\214\002\000\000\000\000\000\000" # Uses: 1501
"\032\000\000\000\000\000\000\000" # Uses: 1530
"\377\377\377\377\377\377\001\213" # Uses: 1439
"\001'" # Uses: 1493
"\000\000\000\011" # Uses: 1439
"\001\000\000\000\000\000\0029" # Uses: 1515
"\000\000\000\372" # Uses: 1488
"\000\000\000\000\000\000\000\001" # Uses: 1411
"U\035\253" # Uses: 1448
"\177\000\000\003" # Uses: 1393
"\377\020" # Uses: 1423
"\026\013\200\015" # Uses: 1395
"\000\000\002\210" # Uses: 1449
" \000\000\020" # Uses: 1434
"\377\377\377\000" # Uses: 1384
"\021\000\000\000" # Uses: 1381
"'\000" # Uses: 1460
"\002\000\000\000\000\000\000\000" # Uses: 1390
"\377\377\377\377\377\377\377\014" # Uses: 1371
"\010\000\000\000\000\000\000\000" # Uses: 1380
"V\014\000\000\000\000\000\000" # Uses: 1351
"\003\000\000\200" # Uses: 1289
"\003\252\252\252\252\252\252\252" # Uses: 1345
"\377\377\377\007" # Uses: 1332
"\000\000\000\000\000\000\0002" # Uses: 1260
"\200\377\377\377\377\377\377\377" # Uses: 1262
"0\015\006\031*\206H\206\367\015\001\001\013\005\000" # Uses: 1233
"\377\026" # Uses: 1168
"\004\000\000\000\000\000\000\000" # Uses: 1161
"\022\000\000\000" # Uses: 1124
"\000\000\000\200" # Uses: 1149
"\000\000\000\000\000\000\012\351" # Uses: 1161
"\001\000\000\000\000\000\000\006" # Uses: 1061
"\372\377\377\377" # Uses: 1133
"\377\377\377\014" # Uses: 1084
"!\035\016" # Uses: 952
"\030\000" # Uses: 882
"\000\000\000\000\000\000\000\023" # Uses: 868
"\023\000" # Uses: 906
"#\006\001" # Uses: 843
"\377\377\377\377\377\377\377?" # Uses: 824
"4\005\000\000\000\000\000\000" # Uses: 834
"\377\377\377\377\377\377\377\013" # Uses: 749
"7\000\000\000\000\000\000\000" # Uses: 767
"\000\000\000\006" # Uses: 747
"U\035\016" # Uses: 682
"J\000\000\000\000\000\000\000" # Uses: 742
"U\035\017" # Uses: 574
"\377\377\377\012" # Uses: 559
"\377\350" # Uses: 543
"\377\023" # Uses: 542
"\001\000\000\005" # Uses: 554
"?\000\000\017" # Uses: 530
"\001\014" # Uses: 434
"\345\007\000\000\000\000\000\000" # Uses: 405
":\017\000\000\000\000\000\000" # Uses: 490
"\000\000\000\000\000\000\000\004" # Uses: 346
"\017\000\000 " # Uses: 295
"q\010\000\000\000\000\000\000" # Uses: 305
"\004\000\000\000" # Uses: 277
"\000\000\000\000\000\000\000\014" # Uses: 246
"\001\000\000\026" # Uses: 209
"\000\000\000\377" # Uses: 207
"\241\000\000\003" # Uses: 195
"\001\000" # Uses: 145
"U\027#" # Uses: 155
"\023\001\000\000\000\000\000\000" # Uses: 164
"\377\377\377\377\377\377\377\007" # Uses: 57
"0\015\006\011!\206H\206\367\015\001\001\013\005\000" # Uses: 54
###### End of recommended dictionary. ######
Done 3593419 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.LjsmfCpOpV corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.ZeSRTRr68y corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#42248127	REDUCE cov: 446 ft: 817 corp: 227/8753b lim: 4096 exec/s: 502953 rss: 43Mb L: 7/133 MS: 4 InsertByte-InsertByte-EraseBytes-ShuffleBytes-
#42934593	NEW    cov: 446 ft: 819 corp: 228/8856b lim: 4096 exec/s: 499239 rss: 43Mb L: 103/133 MS: 1 CopyPart-
#43699544	REDUCE cov: 446 ft: 819 corp: 228/8849b lim: 4096 exec/s: 502293 rss: 43Mb L: 96/133 MS: 1 EraseBytes-
#43910492	REDUCE cov: 446 ft: 819 corp: 228/8847b lim: 4096 exec/s: 498982 rss: 43Mb L: 58/133 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#43948996	REDUCE cov: 446 ft: 819 corp: 228/8843b lim: 4096 exec/s: 499420 rss: 43Mb L: 54/133 MS: 4 ChangeASCIIInt-ChangeASCIIInt-ChangeBinInt-EraseBytes-
#44120713	REDUCE cov: 446 ft: 819 corp: 228/8842b lim: 4096 exec/s: 501371 rss: 43Mb L: 53/133 MS: 2 EraseBytes-CMP- DE: "\000\000\000\000\000\000\000\000"-
#44605792	REDUCE cov: 446 ft: 819 corp: 228/8840b lim: 4096 exec/s: 501188 rss: 43Mb L: 4/133 MS: 4 EraseBytes-CopyPart-InsertByte-ChangeBit-
#45242556	REDUCE cov: 446 ft: 819 corp: 228/8820b lim: 4096 exec/s: 497170 rss: 43Mb L: 75/133 MS: 4 ChangeByte-CMP-PersAutoDict-EraseBytes- DE: "\001\000"-"\002\000\000\000\000\000\000\000"-
#45416769	REDUCE cov: 446 ft: 819 corp: 228/8811b lim: 4096 exec/s: 499085 rss: 43Mb L: 66/133 MS: 3 CopyPart-ChangeASCIIInt-EraseBytes-
#45895843	REDUCE cov: 446 ft: 819 corp: 228/8807b lim: 4096 exec/s: 498867 rss: 43Mb L: 62/133 MS: 4 ChangeBinInt-ChangeByte-CrossOver-EraseBytes-
#46988200	REDUCE cov: 446 ft: 819 corp: 228/8798b lim: 4096 exec/s: 499874 rss: 43Mb L: 53/133 MS: 2 ChangeByte-EraseBytes-
#47031476	REDUCE cov: 446 ft: 819 corp: 228/8797b lim: 4096 exec/s: 500334 rss: 43Mb L: 52/133 MS: 1 EraseBytes-
#47143718	REDUCE cov: 446 ft: 819 corp: 228/8794b lim: 4096 exec/s: 501528 rss: 43Mb L: 49/133 MS: 2 ShuffleBytes-EraseBytes-
#47346399	REDUCE cov: 446 ft: 819 corp: 228/8793b lim: 4096 exec/s: 498383 rss: 43Mb L: 95/133 MS: 1 EraseBytes-
#51375379	NEW    cov: 450 ft: 849 corp: 229/8819b lim: 4096 exec/s: 498790 rss: 43Mb L: 26/133 MS: 5 ChangeBit-ChangeByte-ChangeBit-CopyPart-EraseBytes-
#51431355	NEW    cov: 450 ft: 850 corp: 230/8845b lim: 4096 exec/s: 499333 rss: 43Mb L: 26/133 MS: 1 CrossOver-
#51455639	REDUCE cov: 450 ft: 850 corp: 230/8833b lim: 4096 exec/s: 499569 rss: 43Mb L: 84/133 MS: 4 ChangeByte-CopyPart-ChangeBit-EraseBytes-
#51482890	NEW    cov: 450 ft: 851 corp: 231/8859b lim: 4096 exec/s: 499833 rss: 43Mb L: 26/133 MS: 1 ChangeBit-
#51490664	REDUCE cov: 450 ft: 851 corp: 231/8854b lim: 4096 exec/s: 499909 rss: 43Mb L: 79/133 MS: 4 ChangeASCIIInt-ChangeBit-PersAutoDict-EraseBytes- DE: "\001\000"-
#51497297	REDUCE cov: 450 ft: 851 corp: 231/8849b lim: 4096 exec/s: 499973 rss: 43Mb L: 74/133 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "*\000\000\000\000\000\000\000"-
#51569543	NEW    cov: 450 ft: 852 corp: 232/8875b lim: 4096 exec/s: 500675 rss: 43Mb L: 26/133 MS: 1 ChangeByte-
#51582221	REDUCE cov: 450 ft: 852 corp: 232/8868b lim: 4096 exec/s: 500798 rss: 43Mb L: 67/133 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#51681471	REDUCE cov: 450 ft: 852 corp: 232/8839b lim: 4096 exec/s: 496937 rss: 43Mb L: 51/133 MS: 5 ShuffleBytes-CopyPart-EraseBytes-ChangeBinInt-ChangeByte-
#51837417	NEW    cov: 450 ft: 853 corp: 233/8865b lim: 4096 exec/s: 498436 rss: 43Mb L: 26/133 MS: 1 ChangeBinInt-
#51846188	NEW    cov: 450 ft: 854 corp: 234/8891b lim: 4096 exec/s: 498521 rss: 43Mb L: 26/133 MS: 1 ChangeBit-
#52049887	REDUCE cov: 450 ft: 854 corp: 234/8885b lim: 4096 exec/s: 500479 rss: 43Mb L: 61/133 MS: 4 ChangeBinInt-ChangeASCIIInt-ChangeBinInt-EraseBytes-
#52449803	NEW    cov: 450 ft: 855 corp: 235/8911b lim: 4096 exec/s: 499521 rss: 43Mb L: 26/133 MS: 1 CMP- DE: "\005\000"-
#52490897	REDUCE cov: 450 ft: 855 corp: 235/8909b lim: 4096 exec/s: 499913 rss: 43Mb L: 59/133 MS: 4 PersAutoDict-ShuffleBytes-ChangeBit-EraseBytes- DE: "*\004"-
#52577943	NEW    cov: 450 ft: 856 corp: 236/8935b lim: 4096 exec/s: 500742 rss: 43Mb L: 26/133 MS: 1 ChangeBinInt-
#52652764	REDUCE cov: 450 ft: 856 corp: 236/8934b lim: 4096 exec/s: 501454 rss: 43Mb L: 58/133 MS: 1 EraseBytes-
#52889660	REDUCE cov: 450 ft: 856 corp: 236/8933b lim: 4096 exec/s: 498959 rss: 43Mb L: 57/133 MS: 1 EraseBytes-
#53468570	REDUCE cov: 450 ft: 856 corp: 236/8932b lim: 4096 exec/s: 499706 rss: 43Mb L: 56/133 MS: 5 InsertRepeatedBytes-CrossOver-PersAutoDict-CrossOver-InsertByte- DE: "\000\000\000\000\000\000\000\000"-
#60154320	DONE   cov: 450 ft: 856 corp: 236/8932b lim: 4096 exec/s: 497143 rss: 43Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\012" # Uses: 116341
"\377\377\377\377" # Uses: 128349
"\001\000\000\000" # Uses: 128474
"6\000\000\000\000\000\000\000" # Uses: 116202
"\001\000" # Uses: 129702
"*\000\000\000\000\000\000\000" # Uses: 116212
"\001\000\000\000\000\000\000\000" # Uses: 115683
"\377\000" # Uses: 129726
"\032\000\000`" # Uses: 128247
"\201\000\000\000" # Uses: 128769
"\3760" # Uses: 129381
"*\004" # Uses: 129380
")\376" # Uses: 129770
"\017\000\000 " # Uses: 128147
"\001\000\000\000\000\000\000\013" # Uses: 116093
"\202\377\037\300" # Uses: 128699
"\000\000\000\000\000\000\000\000" # Uses: 116424
"\002\000\000\000\000\000\000\000" # Uses: 116593
"\000\000\000\000\000\000\000\002" # Uses: 116124
"*\001" # Uses: 129226
"\016\003" # Uses: 129386
"\001\000\000\002" # Uses: 128909
"\377\377\377\014" # Uses: 128001
"*\003" # Uses: 128877
"\003*" # Uses: 127765
"\002\000\000\200" # Uses: 126796
"\\\000\000\000\000\000\000\000" # Uses: 113932
"\004\000\000\000\000\000\000\000" # Uses: 113939
"\"\003" # Uses: 126493
"\011\000\000@" # Uses: 125638
"&\000\000\000\000\000\000\000" # Uses: 113325
"%\003" # Uses: 126183
"*\002" # Uses: 126070
"\366\373" # Uses: 125080
"*\023" # Uses: 123164
"\006\000\000\000" # Uses: 114462
"\034\000\000@" # Uses: 105031
"\000\000\000\000" # Uses: 103226
"*J" # Uses: 103755
"\327\001" # Uses: 103261
"\250\003" # Uses: 98825
"\377\377\377\377\377\377\377\001" # Uses: 81880
"\011\000\000\240" # Uses: 84648
"\005\000" # Uses: 15500
###### End of recommended dictionary. ######
Done 60154320 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.ZeSRTRr68y corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.EeEXvOCfRl corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\002\000\000\200" # Uses: 6947
"\001\000\000\201" # Uses: 6834
"\000\000\000\000\000\000\000\004" # Uses: 6976
"\275\001" # Uses: 7125
"\000\000\000\000\000\000\001\025" # Uses: 7069
"\000\026" # Uses: 7027
"\356\377\377\377" # Uses: 6967
"\000\000\000\000\000\000\000," # Uses: 6847
"\004\000\000\240" # Uses: 6938
"\377\002" # Uses: 7003
"\001\211" # Uses: 6961
"\010\002" # Uses: 6828
"\377\377\377\377\377\377\377\200" # Uses: 6995
"\030\000\000 " # Uses: 6888
"\001\000\000\000\000\000\000 " # Uses: 6746
"\001\000\000\026" # Uses: 6783
"\342\001\000\000\000\000\000\000" # Uses: 6640
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \012s\"\362[\217\204\217,U$d\367\264\224\266\364<\365\310^G0\035\006\313d\301V\304\340D" # Uses: 6544
"\001\000\000\000" # Uses: 6394
"\200\000\000\002" # Uses: 6336
"\034\000\000`" # Uses: 6498
"\021\000" # Uses: 6475
"\000\000\000\373" # Uses: 6227
"\333\001\000\000\000\000\000\000" # Uses: 6127
"1\0350\033\006\003U\004\003\014\024/est intermediat2+ca" # Uses: 6193
"]\035\017" # Uses: 6121
"\027\000" # Uses: 6159
"\001\000\000\000\000\000\000\201" # Uses: 6180
"!\000\000\020" # Uses: 6244
"U8\037" # Uses: 6067
"\240\000" # Uses: 6021
"\001\000\000\000\000\000\000\322" # Uses: 6160
"\002\000\000\000\000\000\000\000" # Uses: 6000
"\015\000" # Uses: 5977
"T\000\000\000\000\000\000\000" # Uses: 5999
"\003\252\252\252\252\252\252\252" # Uses: 5972
"U\035\021" # Uses: 5982
"\376\377\377\357" # Uses: 5888
"\004\000\000\000" # Uses: 5984
"\347\000" # Uses: 5863
"\001UUUUUUU" # Uses: 5869
"\011\000" # Uses: 5844
"\377\025" # Uses: 5640
"\001\000\000\200" # Uses: 5872
"\031\000\000\000" # Uses: 5606
"\005\000\000\000" # Uses: 5560
"\011\000\000\000" # Uses: 5631
"\006\000\000\000\000\000\000\000" # Uses: 5476
"\006\000\000\200" # Uses: 5496
"U\377\025" # Uses: 5457
"\001\000\000\003" # Uses: 5525
"\375\320" # Uses: 5280
"\377\377\377\377\377\377\000\360" # Uses: 5153
"\376\377\377\362" # Uses: 4836
"\377\010" # Uses: 4638
"\252\252\252\252\252\252\252\002" # Uses: 4478
"\000\000\000\030" # Uses: 4447
"\363\377\377\377" # Uses: 4457
"\000\000\000\000\000\000\000$" # Uses: 4032
" \001\000\000\000\000\000\000" # Uses: 3938
"\377\377\377\377\377\377\377\012" # Uses: 3604
"\000\000\000\000\000\000\000\017" # Uses: 3626
"U\035[" # Uses: 3123
"\003\000\000\000" # Uses: 3179
"\000\000\000\206" # Uses: 2891
"\020\000\000 " # Uses: 2904
"\001\000\000\000\000\000\000B" # Uses: 2584
"\221\000\000\000\000\000\000\000" # Uses: 2646
"\377\027" # Uses: 2630
"\001\000\000\000\000\000\001=" # Uses: 2469
"\002\000\000\000" # Uses: 2130
"\352\000\000\000\000\000\000\000" # Uses: 2000
"\000\030" # Uses: 1489
"SC\000\000\000\000\000\000" # Uses: 1471
"\354\000\000\000\000\000\000\000" # Uses: 1367
"\020\000\000\000" # Uses: 955
"\361\377\377\377" # Uses: 979
"\000\000\000\000\000\000\000h" # Uses: 546
###### End of recommended dictionary. ######
Done 11890963 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.EeEXvOCfRl corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.ARP0cY9T0U corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"LimitedSubje" # Uses: 6825
"Veents" # Uses: 6760
"L\000\000\000\000\000\000\000" # Uses: 6712
"2\000\000\000" # Uses: 6816
"\023\000\000\000\000\000\000\000" # Uses: 6742
"\377\377\377\377\377\377\377\001" # Uses: 6724
"\000\000\000\000\000\000\000\010" # Uses: 6572
"6\352\226\022\214\211\203\237\266!\370\255\016\036\340\271\302 ob\253{M\242\306vX\223\311\267\316\322" # Uses: 6413
"\001\000\000\000\000\000\000\012" # Uses: 6640
"\034\000\000\000\000\000\000\000" # Uses: 6511
"Conten" # Uses: 6582
"DeltaFr" # Uses: 6450
"\013\000" # Uses: 6415
"\000\000\000\010" # Uses: 6280
"6\316u\355\352\200o\011\205\024V\203)NT\333\337\360/\310!\207\014\365\006z0\215\025\004\276:" # Uses: 6002
"\377\377\377\377\377\377\377%" # Uses: 6225
"\377\377\377\236" # Uses: 6271
"\001\013" # Uses: 6133
"ContentTyp" # Uses: 6244
"Contenquen" # Uses: 6036
"\376\377\377\357" # Uses: 6007
"\372\000\276\307=\331\227\225\337\021b\307\211\230p\004\302l\277\220\257M\264B\366b \336A5J\311" # Uses: 5981
"\001\034" # Uses: 5963
"Versions" # Uses: 5762
"\001\012" # Uses: 5799
"LimiPar0nts" # Uses: 5709
"\001\000\000\000\000\000\000\016" # Uses: 5800
"NumP5re" # Uses: 5654
"VerJHimitedSub" # Uses: 5557
"LimitedS" # Uses: 5633
"BlockedSPKIs" # Uses: 5533
"\010\000\000\000\000\000\000\000" # Uses: 5531
"\377\377\377\377\377\377\377K" # Uses: 5457
"\377\377\377l" # Uses: 5301
"Con" # Uses: 5311
"ContenvType" # Uses: 5313
"\013\000\000\000" # Uses: 5216
"\000\000\000\000\000\000\000\005" # Uses: 5178
"Limi" # Uses: 5132
"\001m" # Uses: 5016
"Seque)ce" # Uses: 4963
"Limited" # Uses: 4824
"\344|\\\322\334\213\253\264\345?\212I\203\222\002u\357o\372\254\260\211\350z,\037\276ZX_\005\355" # Uses: 4535
"\352\022p]\347\304\217o\314\342\313\215\274T.\017\303\212\303\216\010\210\015\320J\002\357g\311:\3415" # Uses: 4603
"\022\000\000\000" # Uses: 4480
"\002\000" # Uses: 4760
"\363\231\352u\220*\000\000" # Uses: 4333
"\000\000\000\000\000\000\000\\" # Uses: 4527
"\000\000*\220u\357\034\363" # Uses: 4398
"\363\377\377\377" # Uses: 4427
"N\000\000\000\000\000\000\000" # Uses: 4129
"\001\000\000\000\000\000\000\004" # Uses: 3850
"Vern" # Uses: 3732
"\206\000\000\000" # Uses: 3651
"\376\377\377\377\377\377\377\177" # Uses: 3560
"Contence" # Uses: 3473
"\001\000\000\000\000\000\0002" # Uses: 3567
"\367\377\377\377" # Uses: 3172
"DeltaFrom" # Uses: 3002
"\365\377\377\377" # Uses: 3026
"+onp" # Uses: 2955
"'\000\000\000\000\000\000\000" # Uses: 2777
"\377\377\377\003" # Uses: 2754
"\000\000\000\000\000\000\000%" # Uses: 2670
"\005\000" # Uses: 1888
"\001\000\000\000\000\000\000\"" # Uses: 1778
",lockedSPKIs" # Uses: 1675
"Limiteonte" # Uses: 1731
"LimiteonteNu" # Uses: 1661
"c\000\000\000\000\000\000\000" # Uses: 1527
"\377\377\377\377\377\377\377\024" # Uses: 1336
"\000\000\000\376" # Uses: 913
"P\000\000\000\000\000\000\000" # Uses: 871
"\377\377\377\357" # Uses: 719
"\001\023" # Uses: 567
"\000\000\000\027" # Uses: 351
"PKIs" # Uses: 170
"\023\000\000\000" # Uses: 170
###### End of recommended dictionary. ######
Done 15739621 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.ARP0cY9T0U corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.5kuZRJFc3g corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\002\000\000@" # Uses: 2793
"$\246" # Uses: 2585
"\001\000\000\000\000\000\000?" # Uses: 2649
"\317\375" # Uses: 2615
"\015\000" # Uses: 2660
"&\002\000\000" # Uses: 2589
"\377\377\003\004" # Uses: 2536
"\027\000\000@" # Uses: 2473
"\001\000\000\000\000\000\000\003" # Uses: 2365
"\001\000\000\000\000\000\0003" # Uses: 2374
"\177\000\000\000" # Uses: 2184
"\0025" # Uses: 2134
"\377\377" # Uses: 2240
"\0144" # Uses: 2163
"\000\000\000\000\000\000\0000" # Uses: 2106
":*\000\000" # Uses: 2207
"\011\000\000\000\000\000\000\000" # Uses: 2081
"\000\000\000\000\000\000\000\013" # Uses: 2126
"(\002" # Uses: 2155
"\034\000\000\000\000\000\000\000" # Uses: 2145
"\001\000\000\000\000\000\000\001" # Uses: 2002
"\377\377\377\377\377\377\377$" # Uses: 2055
"\177\377\377\377\377\377\377\377" # Uses: 2121
"\377\377\377\377\377\377\377\001" # Uses: 2019
"\375\377" # Uses: 2051
"\001\200" # Uses: 2048
"\000\00000" # Uses: 1989
"/\000\000\000\000\000\000\000" # Uses: 2031
"\010-" # Uses: 1984
"\237\003" # Uses: 1979
"\027\000\000\000\000\000\000\000" # Uses: 1985
"\377\377\377\377\377\377\377\003" # Uses: 1817
"\000\000\000\000\000\000\000\014" # Uses: 1850
"\377\377\377\010" # Uses: 1831
"\000\200" # Uses: 1870
"\012\000\000\000\000\000\000\000" # Uses: 1727
"\001\000" # Uses: 1807
"\377\377\377\377\377\377\377\017" # Uses: 1684
"\000\000\000\000\000\000\000\017" # Uses: 1596
"\377\022" # Uses: 1515
"\001\000\000\000\000\000\000\015" # Uses: 1589
"\370\000" # Uses: 1593
"\000\00088" # Uses: 1504
"\320\375\000\000" # Uses: 1479
"\377\377\377\377\377\377\377\002" # Uses: 1442
"\376\376" # Uses: 1454
"\317\375\000\000" # Uses: 1473
"\000\000\000\000\000\000\000," # Uses: 1283
"\377\377\377\002" # Uses: 1357
"\377\377\377\377\377\377\377a" # Uses: 1175
"\022\000\000\000\000\000\000\000" # Uses: 1157
"\035\000\000@" # Uses: 1138
"\000\000\000\010" # Uses: 1090
"\377\376" # Uses: 1053
"\002\000\000\000\000\000\000\000" # Uses: 1011
"\300\000\000\003" # Uses: 995
"\001\000!\371" # Uses: 977
"\000\006" # Uses: 773
"\377\377\377\377\377\377\377\000" # Uses: 725
"\000\00012" # Uses: 636
"\300\000\000\015" # Uses: 641
"\000\000\000\200" # Uses: 663
"\000\000\000\000\000\000\000\015" # Uses: 564
"\001\000=7" # Uses: 570
"\001\000\377\376" # Uses: 543
"\300\000\000C" # Uses: 506
"\000\002\000\000" # Uses: 336
"\027\000" # Uses: 343
"\377\377\377\377\377\377\377\006" # Uses: 323
"\001\000\000\000\000\000\000\002" # Uses: 289
"\273\273" # Uses: 291
"\010\000\000\000\000\000\000\000" # Uses: 238
"\201\000\000\037" # Uses: 228
"30" # Uses: 168
"\003\000\000\000\000\000\000\000" # Uses: 144
"\377\377\377\037" # Uses: 162
"\006\000\000\000" # Uses: 134
"8\000\000\000\000\000\000\000" # Uses: 86
###### End of recommended dictionary. ######
Done 4142575 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.5kuZRJFc3g corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.z8KULrjOOI corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 114
```
#2103979	REDUCE cov: 2126 ft: 13936 corp: 3447/448Kb lim: 702 exec/s: 18785 rss: 43Mb L: 386/697 MS: 1 EraseBytes-
#2104073	REDUCE cov: 2126 ft: 13936 corp: 3447/448Kb lim: 702 exec/s: 18786 rss: 43Mb L: 114/697 MS: 4 ChangeBit-InsertByte-ChangeBit-EraseBytes-
#2104413	REDUCE cov: 2126 ft: 13936 corp: 3447/448Kb lim: 702 exec/s: 18789 rss: 43Mb L: 54/697 MS: 5 ChangeBit-ChangeASCIIInt-ChangeByte-PersAutoDict-EraseBytes- DE: "\0017"-
#2104939	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18794 rss: 43Mb L: 457/697 MS: 1 CopyPart-
#2105124	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18795 rss: 43Mb L: 125/697 MS: 5 ChangeASCIIInt-InsertRepeatedBytes-InsertByte-ChangeASCIIInt-EraseBytes-
#2105370	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18797 rss: 43Mb L: 68/697 MS: 1 EraseBytes-
#2105392	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18798 rss: 43Mb L: 219/697 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377l"-
#2105883	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18636 rss: 43Mb L: 591/697 MS: 1 EraseBytes-
#2105961	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18636 rss: 43Mb L: 16/697 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#2106173	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18638 rss: 43Mb L: 333/697 MS: 2 ChangeBit-EraseBytes-
#2106484	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18641 rss: 43Mb L: 158/697 MS: 1 EraseBytes-
#2106890	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18645 rss: 43Mb L: 133/697 MS: 1 EraseBytes-
#2107012	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18646 rss: 43Mb L: 131/697 MS: 2 ShuffleBytes-EraseBytes-
#2107068	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18646 rss: 43Mb L: 200/697 MS: 1 EraseBytes-
#2107444	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18649 rss: 43Mb L: 9/697 MS: 1 EraseBytes-
#2107806	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18653 rss: 43Mb L: 29/697 MS: 2 ChangeBit-EraseBytes-
#2107959	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18654 rss: 43Mb L: 596/697 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#2108305	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18657 rss: 43Mb L: 100/697 MS: 1 EraseBytes-
#2108378	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18658 rss: 43Mb L: 7/697 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#2109055	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18664 rss: 43Mb L: 136/697 MS: 2 ChangeByte-EraseBytes-
#2109409	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18667 rss: 43Mb L: 407/697 MS: 4 ChangeASCIIInt-ChangeBinInt-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000I"-
#2109450	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18667 rss: 43Mb L: 27/697 MS: 1 EraseBytes-
#2109516	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18668 rss: 43Mb L: 41/697 MS: 1 EraseBytes-
#2109727	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18670 rss: 43Mb L: 17/697 MS: 1 EraseBytes-
#2109753	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 702 exec/s: 18670 rss: 43Mb L: 426/697 MS: 1 EraseBytes-
#2110753	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 711 exec/s: 18679 rss: 43Mb L: 582/697 MS: 5 InsertByte-ChangeASCIIInt-CMP-ChangeByte-EraseBytes- DE: "0.3.4"-
#2110895	REDUCE cov: 2126 ft: 13937 corp: 3448/448Kb lim: 711 exec/s: 18680 rss: 43Mb L: 24/697 MS: 2 ChangeASCIIInt-EraseBytes-
#2110971	NEW    cov: 2126 ft: 13943 corp: 3449/448Kb lim: 711 exec/s: 18681 rss: 43Mb L: 684/697 MS: 1 CopyPart-
#2111056	REDUCE cov: 2126 ft: 13943 corp: 3449/448Kb lim: 711 exec/s: 18681 rss: 43Mb L: 36/697 MS: 5 ChangeBinInt-ChangeByte-ShuffleBytes-ShuffleBytes-EraseBytes-
#2111083	REDUCE cov: 2126 ft: 13943 corp: 3449/448Kb lim: 711 exec/s: 18682 rss: 43Mb L: 159/697 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\000\000"-
#2111100	REDUCE cov: 2126 ft: 13943 corp: 3449/448Kb lim: 711 exec/s: 18682 rss: 43Mb L: 9/697 MS: 2 ShuffleBytes-EraseBytes-
#2111483	REDUCE cov: 2126 ft: 13943 corp: 3449/448Kb lim: 711 exec/s: 18685 rss: 43Mb L: 23/697 MS: 3 ChangeASCIIInt-ChangeBit-EraseBytes-
#2111548	NEW    cov: 2126 ft: 13945 corp: 3450/449Kb lim: 711 exec/s: 18686 rss: 43Mb L: 691/697 MS: 5 CopyPart-CrossOver-CopyPart-ShuffleBytes-CMP- DE: "loct"-
#2111552	NEW    cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18686 rss: 43Mb L: 679/697 MS: 4 ChangeByte-ShuffleBytes-ChangeASCIIInt-CopyPart-
#2112003	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18690 rss: 43Mb L: 6/697 MS: 1 EraseBytes-
#2112019	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18690 rss: 43Mb L: 150/697 MS: 1 EraseBytes-
#2112041	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18690 rss: 43Mb L: 517/697 MS: 2 ChangeBit-EraseBytes-
#2112233	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18692 rss: 43Mb L: 164/697 MS: 2 ChangeByte-EraseBytes-
#2112356	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18693 rss: 43Mb L: 282/697 MS: 3 ShuffleBytes-EraseBytes-CMP- DE: "2044"-
#2112537	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18695 rss: 43Mb L: 14/697 MS: 1 EraseBytes-
#2112708	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18696 rss: 43Mb L: 57/697 MS: 1 EraseBytes-
#2112749	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18696 rss: 43Mb L: 89/697 MS: 1 EraseBytes-
#2112885	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 711 exec/s: 18698 rss: 43Mb L: 90/697 MS: 1 EraseBytes-
#2114201	REDUCE cov: 2126 ft: 13948 corp: 3451/450Kb lim: 720 exec/s: 18709 rss: 43Mb L: 12/697 MS: 1 EraseBytes-
#2114691	REDUCE cov: 2126 ft: 13948 corp: 3451/449Kb lim: 720 exec/s: 18549 rss: 43Mb L: 359/697 MS: 5 ChangeBinInt-InsertByte-EraseBytes-ChangeBit-CopyPart-
#2114814	NEW    cov: 2126 ft: 13949 corp: 3452/450Kb lim: 720 exec/s: 18551 rss: 43Mb L: 433/697 MS: 3 InsertByte-EraseBytes-CopyPart-
#2114945	REDUCE cov: 2126 ft: 13949 corp: 3452/450Kb lim: 720 exec/s: 18552 rss: 43Mb L: 205/697 MS: 1 EraseBytes-
#2115661	REDUCE cov: 2126 ft: 13949 corp: 3452/450Kb lim: 720 exec/s: 18558 rss: 43Mb L: 4/697 MS: 1 EraseBytes-

thread '<unnamed>' (5279) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5279== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 3 InsertRepeatedBytes-ShuffleBytes-CopyPart-; base unit: 8fb79fbbaf2967167c441edd947c84a1acea0f20
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-542bf6526529c7d95b5a47a80005c8bbf8afa500

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-542bf6526529c7d95b5a47a80005c8bbf8afa500

Output of `std::fmt::Debug`:

	[52, 44, 49, 50, 55, 46, 48, 32, 32, 108, 99, 97, 111, 99, 108, 101, 111, 99, 97, 0, 0, 0, 108, 48, 46, 53, 53, 98, 100, 195, 179, 121, 46, 120, 110, 45, 45, 114, 105, 115, 104, 102, 52, 102, 102, 45, 53, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 100, 102, 102, 102, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 58, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 58, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 114, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 114, 0, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 114, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 45, 53, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 112, 102, 102, 102, 116, 109, 194, 179, 109, 103, 99, 111, 102, 49, 109, 97, 109, 111, 97, 50, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 98, 116, 10]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-542bf6526529c7d95b5a47a80005c8bbf8afa500

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-542bf6526529c7d95b5a47a80005c8bbf8afa500

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.z8KULrjOOI corpus/dns_hosts_parse`
```
reasons:
```
17741-#2114945	REDUCE cov: 2126 ft: 13949 corp: 3452/450Kb lim: 720 exec/s: 18552 rss: 43Mb L: 205/697 MS: 1 EraseBytes-
17742-#2115661	REDUCE cov: 2126 ft: 13949 corp: 3452/450Kb lim: 720 exec/s: 18558 rss: 43Mb L: 4/697 MS: 1 EraseBytes-
17743-
17744:thread '<unnamed>' (5279) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
17745-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
17746-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
17747-==5279== ERROR: libFuzzer: deadly signal
17748-NOTE: libFuzzer has rudimentary signal handlers.
17749-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
17750-SUMMARY: libFuzzer: deadly signal
17751-MS: 3 InsertRepeatedBytes-ShuffleBytes-CopyPart-; base unit: 8fb79fbbaf2967167c441edd947c84a1acea0f20
17752-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-542bf6526529c7d95b5a47a80005c8bbf8afa500
17753-
17754-────────────────────────────────────────────────────────────────────────────────
17755-
17756-Failing input:
17757-
17758-	artifacts/dns_hosts_parse/crash-542bf6526529c7d95b5a47a80005c8bbf8afa500
17759-
17760-Output of `std::fmt::Debug`:
17761-
17762-	[52, 44, 49, 50, 55, 46, 48, 32, 32, 108, 99, 97, 111, 99, 108, 101, 111, 99, 97, 0, 0, 0, 108, 48, 46, 53, 53, 98, 100, 195, 179, 121, 46, 120, 110, 45, 45, 114, 105, 115, 104, 102, 52, 102, 102, 45, 53, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 100, 102, 102, 102, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 58, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 58, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 114, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 114, 0, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 54, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 114, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 45, 53, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 112, 102, 102, 102, 116, 109, 194, 179, 109, 103, 99, 111, 102, 49, 109, 97, 109, 111, 97, 50, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 102, 98, 116, 10]
17763-
17764-Reproduce with:
17765-
17766-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-542bf6526529c7d95b5a47a80005c8bbf8afa500
17767-
17768-Minimize test case with:
17769-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.obNJgX6pAW corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#23647	REDUCE cov: 44 ft: 64 corp: 23/496b lim: 187 exec/s: 0 rss: 42Mb L: 14/113 MS: 1 EraseBytes-
#29575	REDUCE cov: 44 ft: 64 corp: 23/495b lim: 243 exec/s: 0 rss: 42Mb L: 39/113 MS: 3 ChangeByte-EraseBytes-ChangeBinInt-
#36721	REDUCE cov: 44 ft: 64 corp: 23/493b lim: 313 exec/s: 0 rss: 42Mb L: 37/113 MS: 1 EraseBytes-
#49739	REDUCE cov: 44 ft: 64 corp: 23/492b lim: 441 exec/s: 0 rss: 42Mb L: 13/113 MS: 3 PersAutoDict-CrossOver-EraseBytes- DE: "\001\000\000\000"-
#59120	REDUCE cov: 44 ft: 64 corp: 23/491b lim: 531 exec/s: 0 rss: 42Mb L: 33/113 MS: 1 EraseBytes-
#67488	REDUCE cov: 44 ft: 64 corp: 23/490b lim: 612 exec/s: 0 rss: 42Mb L: 112/112 MS: 3 CMP-EraseBytes-InsertByte- DE: "\001\000"-
#97239	REDUCE cov: 44 ft: 64 corp: 23/489b lim: 900 exec/s: 0 rss: 42Mb L: 111/111 MS: 1 EraseBytes-
#117726	REDUCE cov: 44 ft: 64 corp: 23/484b lim: 1096 exec/s: 0 rss: 42Mb L: 20/111 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#128327	REDUCE cov: 44 ft: 64 corp: 23/483b lim: 1196 exec/s: 0 rss: 42Mb L: 110/110 MS: 1 EraseBytes-
#143185	REDUCE cov: 44 ft: 64 corp: 23/481b lim: 1336 exec/s: 0 rss: 42Mb L: 18/110 MS: 3 PersAutoDict-CrossOver-EraseBytes- DE: "\001\000"-
#182708	REDUCE cov: 44 ft: 64 corp: 23/480b lim: 1726 exec/s: 0 rss: 42Mb L: 36/110 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#203625	REDUCE cov: 44 ft: 64 corp: 23/479b lim: 1926 exec/s: 0 rss: 42Mb L: 32/110 MS: 2 EraseBytes-CrossOver-
#209651	REDUCE cov: 44 ft: 64 corp: 23/473b lim: 1976 exec/s: 0 rss: 42Mb L: 26/110 MS: 1 EraseBytes-
#323687	REDUCE cov: 44 ft: 64 corp: 23/472b lim: 3101 exec/s: 0 rss: 42Mb L: 17/110 MS: 1 EraseBytes-
#390116	REDUCE cov: 44 ft: 64 corp: 23/471b lim: 3761 exec/s: 0 rss: 42Mb L: 25/110 MS: 4 EraseBytes-ChangeByte-ChangeBit-CrossOver-
#728303	REDUCE cov: 44 ft: 64 corp: 23/470b lim: 4096 exec/s: 0 rss: 42Mb L: 32/110 MS: 2 EraseBytes-ChangeBit-
#766895	REDUCE cov: 44 ft: 64 corp: 23/468b lim: 4096 exec/s: 0 rss: 42Mb L: 108/108 MS: 2 CopyPart-EraseBytes-
#804072	REDUCE cov: 44 ft: 64 corp: 23/467b lim: 4096 exec/s: 0 rss: 42Mb L: 107/107 MS: 2 CopyPart-EraseBytes-
#807046	REDUCE cov: 44 ft: 64 corp: 23/466b lim: 4096 exec/s: 0 rss: 42Mb L: 61/107 MS: 4 EraseBytes-ChangeByte-CopyPart-CopyPart-
#808769	REDUCE cov: 44 ft: 64 corp: 23/465b lim: 4096 exec/s: 0 rss: 42Mb L: 24/107 MS: 3 EraseBytes-InsertByte-CrossOver-
#816294	REDUCE cov: 44 ft: 64 corp: 23/463b lim: 4096 exec/s: 0 rss: 42Mb L: 19/107 MS: 5 CopyPart-ChangeBit-ShuffleBytes-ChangeByte-EraseBytes-
#937864	REDUCE cov: 44 ft: 64 corp: 23/458b lim: 4096 exec/s: 0 rss: 42Mb L: 27/107 MS: 5 ChangeByte-ChangeBit-CMP-EraseBytes-CrossOver- DE: "\004\000\000\000\000\000\000\000"-
#963782	REDUCE cov: 44 ft: 64 corp: 23/457b lim: 4096 exec/s: 0 rss: 42Mb L: 35/107 MS: 3 ChangeByte-EraseBytes-CopyPart-
#1095903	REDUCE cov: 44 ft: 64 corp: 23/456b lim: 4096 exec/s: 0 rss: 42Mb L: 26/107 MS: 1 EraseBytes-
#1156845	REDUCE cov: 44 ft: 64 corp: 23/455b lim: 4096 exec/s: 0 rss: 42Mb L: 25/107 MS: 2 CopyPart-EraseBytes-
#1234507	REDUCE cov: 44 ft: 64 corp: 23/454b lim: 4096 exec/s: 0 rss: 42Mb L: 34/107 MS: 2 CopyPart-EraseBytes-
#1261964	REDUCE cov: 44 ft: 64 corp: 23/453b lim: 4096 exec/s: 0 rss: 42Mb L: 60/107 MS: 2 EraseBytes-ChangeBinInt-
#1583528	REDUCE cov: 44 ft: 64 corp: 23/452b lim: 4096 exec/s: 1583528 rss: 42Mb L: 33/107 MS: 5 ShuffleBytes-ChangeBit-InsertByte-CopyPart-EraseBytes-
#1675940	REDUCE cov: 44 ft: 64 corp: 23/450b lim: 4096 exec/s: 1675940 rss: 42Mb L: 23/107 MS: 2 CopyPart-EraseBytes-
#1982857	REDUCE cov: 44 ft: 64 corp: 23/449b lim: 4096 exec/s: 1982857 rss: 42Mb L: 23/107 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#2182039	REDUCE cov: 44 ft: 64 corp: 23/447b lim: 4096 exec/s: 2182039 rss: 42Mb L: 105/105 MS: 2 CrossOver-EraseBytes-
#2498613	REDUCE cov: 44 ft: 64 corp: 23/446b lim: 4096 exec/s: 2498613 rss: 42Mb L: 32/105 MS: 4 EraseBytes-ChangeBit-ChangeByte-CopyPart-
#2855979	REDUCE cov: 44 ft: 64 corp: 23/445b lim: 4096 exec/s: 1427989 rss: 42Mb L: 22/105 MS: 3 EraseBytes-ChangeBinInt-CopyPart-
#3046432	REDUCE cov: 44 ft: 64 corp: 23/444b lim: 4096 exec/s: 1523216 rss: 42Mb L: 59/105 MS: 3 EraseBytes-CMP-PersAutoDict- DE: "\000\000"-"\001\000"-
#3406260	REDUCE cov: 44 ft: 64 corp: 23/443b lim: 4096 exec/s: 1703130 rss: 42Mb L: 58/105 MS: 3 EraseBytes-ShuffleBytes-CrossOver-
#4074708	REDUCE cov: 44 ft: 64 corp: 23/442b lim: 4096 exec/s: 2037354 rss: 42Mb L: 57/105 MS: 3 ChangeByte-CopyPart-EraseBytes-
#4163128	REDUCE cov: 44 ft: 64 corp: 23/441b lim: 4096 exec/s: 2081564 rss: 42Mb L: 56/105 MS: 5 CrossOver-ChangeBit-ChangeBit-EraseBytes-ChangeBinInt-
#4194304	pulse  cov: 44 ft: 64 corp: 23/441b lim: 4096 exec/s: 2097152 rss: 42Mb
#4232221	REDUCE cov: 44 ft: 64 corp: 23/439b lim: 4096 exec/s: 1410740 rss: 42Mb L: 103/103 MS: 3 CrossOver-ChangeBit-EraseBytes-
#4261603	REDUCE cov: 44 ft: 64 corp: 23/438b lim: 4096 exec/s: 1420534 rss: 42Mb L: 102/102 MS: 2 CMP-EraseBytes- DE: "\001\000"-
#4280264	REDUCE cov: 44 ft: 64 corp: 23/436b lim: 4096 exec/s: 1426754 rss: 42Mb L: 54/102 MS: 1 EraseBytes-
#4307940	REDUCE cov: 44 ft: 64 corp: 23/435b lim: 4096 exec/s: 1435980 rss: 42Mb L: 101/101 MS: 1 EraseBytes-
#4386477	REDUCE cov: 44 ft: 64 corp: 23/434b lim: 4096 exec/s: 1462159 rss: 42Mb L: 31/101 MS: 2 EraseBytes-CopyPart-
#4503804	REDUCE cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1501268 rss: 42Mb L: 100/100 MS: 2 ShuffleBytes-EraseBytes-
#5539522	REDUCE cov: 44 ft: 64 corp: 23/432b lim: 4096 exec/s: 1846507 rss: 42Mb L: 30/100 MS: 3 ShuffleBytes-CrossOver-EraseBytes-
#5691411	REDUCE cov: 44 ft: 64 corp: 23/431b lim: 4096 exec/s: 1422852 rss: 42Mb L: 53/100 MS: 4 ChangeBinInt-ChangeBinInt-CrossOver-EraseBytes-
#5741268	REDUCE cov: 44 ft: 64 corp: 23/430b lim: 4096 exec/s: 1435317 rss: 42Mb L: 99/99 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#6676857	REDUCE cov: 44 ft: 64 corp: 23/428b lim: 4096 exec/s: 1669214 rss: 42Mb L: 97/97 MS: 4 CopyPart-EraseBytes-CopyPart-CrossOver-
#7073160	REDUCE cov: 44 ft: 64 corp: 23/424b lim: 4096 exec/s: 1414632 rss: 42Mb L: 49/97 MS: 3 EraseBytes-ChangeByte-CrossOver-
#7456703	REDUCE cov: 44 ft: 64 corp: 23/422b lim: 4096 exec/s: 1491340 rss: 42Mb L: 47/97 MS: 3 ChangeBit-CopyPart-EraseBytes-
#8388608	pulse  cov: 44 ft: 64 corp: 23/422b lim: 4096 exec/s: 1677721 rss: 42Mb
#8555857	REDUCE cov: 44 ft: 64 corp: 23/420b lim: 4096 exec/s: 1425976 rss: 42Mb L: 95/95 MS: 4 CopyPart-CopyPart-ChangeByte-EraseBytes-
#8775764	REDUCE cov: 44 ft: 64 corp: 23/419b lim: 4096 exec/s: 1462627 rss: 42Mb L: 21/95 MS: 2 CopyPart-EraseBytes-
#9777802	REDUCE cov: 44 ft: 64 corp: 23/413b lim: 4096 exec/s: 1629633 rss: 42Mb L: 89/89 MS: 3 InsertByte-InsertRepeatedBytes-EraseBytes-
#9792641	REDUCE cov: 44 ft: 64 corp: 23/411b lim: 4096 exec/s: 1632106 rss: 42Mb L: 87/87 MS: 4 CMP-ShuffleBytes-ChangeBit-EraseBytes- DE: "\001\000"-
#9905858	REDUCE cov: 44 ft: 64 corp: 23/410b lim: 4096 exec/s: 1415122 rss: 42Mb L: 86/86 MS: 2 EraseBytes-ShuffleBytes-
#9978713	REDUCE cov: 44 ft: 64 corp: 23/409b lim: 4096 exec/s: 1425530 rss: 42Mb L: 85/85 MS: 5 CopyPart-InsertByte-ChangeByte-EraseBytes-EraseBytes-
#9984639	REDUCE cov: 44 ft: 64 corp: 23/407b lim: 4096 exec/s: 1426377 rss: 42Mb L: 83/83 MS: 1 EraseBytes-
#10058585	REDUCE cov: 44 ft: 64 corp: 23/406b lim: 4096 exec/s: 1436940 rss: 42Mb L: 82/82 MS: 1 EraseBytes-
#10212480	REDUCE cov: 44 ft: 64 corp: 23/405b lim: 4096 exec/s: 1458925 rss: 42Mb L: 81/81 MS: 5 InsertByte-InsertByte-EraseBytes-EraseBytes-CopyPart-
#10277452	REDUCE cov: 44 ft: 64 corp: 23/404b lim: 4096 exec/s: 1468207 rss: 42Mb L: 46/81 MS: 2 CopyPart-EraseBytes-
#10309053	REDUCE cov: 44 ft: 64 corp: 23/403b lim: 4096 exec/s: 1472721 rss: 42Mb L: 80/80 MS: 1 EraseBytes-
#10350646	REDUCE cov: 44 ft: 64 corp: 23/401b lim: 4096 exec/s: 1478663 rss: 42Mb L: 78/78 MS: 3 EraseBytes-ChangeBit-CopyPart-
#10851074	REDUCE cov: 44 ft: 64 corp: 23/400b lim: 4096 exec/s: 1550153 rss: 42Mb L: 77/77 MS: 3 CopyPart-ChangeBit-EraseBytes-
#10955921	REDUCE cov: 44 ft: 64 corp: 23/399b lim: 4096 exec/s: 1565131 rss: 42Mb L: 29/77 MS: 2 CopyPart-EraseBytes-
#16777216	pulse  cov: 44 ft: 64 corp: 23/399b lim: 4096 exec/s: 1525201 rss: 42Mb
#17285343	REDUCE cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1440445 rss: 42Mb L: 45/77 MS: 2 EraseBytes-CopyPart-
#33554432	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1458888 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1427848 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1412818 rss: 42Mb
#169155498	DONE   cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1397979 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000" # Uses: 2631762
"\377\377\377\377" # Uses: 2632895
"\377\377\377\377\377\377\377!" # Uses: 2558279
"\001\000" # Uses: 2670296
"\004\000\000\000\000\000\000\000" # Uses: 2535091
"\000\000" # Uses: 2608956
###### End of recommended dictionary. ######
Done 169155498 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.obNJgX6pAW corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.ejF3vlDMUx corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#16006059	REDUCE cov: 247 ft: 693 corp: 127/26Kb lim: 4096 exec/s: 200075 rss: 42Mb L: 260/2851 MS: 3 EraseBytes-InsertRepeatedBytes-PersAutoDict- DE: "\003\000\000\000"-
#16017595	REDUCE cov: 247 ft: 693 corp: 127/26Kb lim: 4096 exec/s: 200219 rss: 42Mb L: 38/2851 MS: 1 EraseBytes-
#16276963	REDUCE cov: 247 ft: 693 corp: 127/26Kb lim: 4096 exec/s: 198499 rss: 42Mb L: 92/2851 MS: 3 CMP-ChangeBit-EraseBytes- DE: "\003www\001\001\001\001\001\001\001\001\001\001\004name\004test\000\000\024\000\001"-
#16390660	REDUCE cov: 247 ft: 693 corp: 127/26Kb lim: 4096 exec/s: 199886 rss: 42Mb L: 92/2851 MS: 2 ShuffleBytes-EraseBytes-
#16519672	REDUCE cov: 247 ft: 693 corp: 127/26Kb lim: 4096 exec/s: 199032 rss: 42Mb L: 232/2851 MS: 2 InsertByte-EraseBytes-
#16777216	pulse  cov: 247 ft: 693 corp: 127/26Kb lim: 4096 exec/s: 199728 rss: 42Mb
#17057818	REDUCE cov: 247 ft: 693 corp: 127/26Kb lim: 4096 exec/s: 200680 rss: 42Mb L: 77/2851 MS: 1 EraseBytes-
#17186515	NEW    cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199843 rss: 42Mb L: 75/2851 MS: 2 ChangeByte-CrossOver-
#17207181	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200083 rss: 42Mb L: 227/2851 MS: 1 EraseBytes-
#17236501	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200424 rss: 42Mb L: 2837/2851 MS: 5 ChangeBinInt-ChangeByte-ChangeASCIIInt-ChangeBit-EraseBytes-
#17502067	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 198887 rss: 42Mb L: 21/2851 MS: 1 EraseBytes-
#17786258	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199845 rss: 42Mb L: 222/2851 MS: 1 EraseBytes-
#17807592	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200085 rss: 42Mb L: 749/2851 MS: 4 ChangeByte-ChangeBinInt-ChangeBit-EraseBytes-
#17887519	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 198750 rss: 42Mb L: 37/2851 MS: 2 ChangeBit-EraseBytes-
#18104040	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 198945 rss: 42Mb L: 1341/2851 MS: 1 EraseBytes-
#19053543	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200563 rss: 42Mb L: 1333/2851 MS: 3 EraseBytes-ChangeASCIIInt-InsertByte-
#19441386	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200426 rss: 42Mb L: 738/2851 MS: 3 EraseBytes-CopyPart-EraseBytes-
#19648589	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200495 rss: 42Mb L: 64/2851 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#20259458	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200588 rss: 42Mb L: 47/2851 MS: 4 InsertByte-ShuffleBytes-CopyPart-EraseBytes-
#20279412	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 198817 rss: 42Mb L: 102/2851 MS: 4 ChangeBinInt-EraseBytes-ChangeByte-EraseBytes-
#21307749	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199137 rss: 42Mb L: 469/2851 MS: 2 EraseBytes-CopyPart-
#21721859	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199283 rss: 42Mb L: 23/2851 MS: 5 EraseBytes-ShuffleBytes-EraseBytes-CopyPart-EraseBytes-
#22152655	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199573 rss: 42Mb L: 22/2851 MS: 1 EraseBytes-
#22179012	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199810 rss: 42Mb L: 101/2851 MS: 2 ChangeByte-EraseBytes-
#22232363	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 200291 rss: 42Mb L: 99/2851 MS: 1 EraseBytes-
#22315964	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199249 rss: 42Mb L: 98/2851 MS: 1 EraseBytes-
#23373166	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199770 rss: 42Mb L: 88/2851 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\005\000\001"-
#23571543	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199758 rss: 42Mb L: 2842/2851 MS: 2 ChangeByte-EraseBytes-
#23922405	REDUCE cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199353 rss: 42Mb L: 333/2851 MS: 2 ChangeBit-EraseBytes-
#24099615	DONE   cov: 247 ft: 694 corp: 128/26Kb lim: 4096 exec/s: 199170 rss: 42Mb
###### Recommended dictionary. ######
"\013\000\000\000\000\000\000\000" # Uses: 49300
"\034\000\000\000\000\000\000\000" # Uses: 48981
"\000\000\000\000\000\000\000." # Uses: 49763
"\001\000" # Uses: 49357
"\003www\006google\003ckm\000\000\001\000\001" # Uses: 48972
"\001\000\000\000\000\000\000\012" # Uses: 49079
"\377\377" # Uses: 49197
"\321\377\377\377" # Uses: 49439
"\012\252\252\252\252\252\252\252" # Uses: 49298
"\377\377\377\377" # Uses: 49498
"\016\000\000\000" # Uses: 49480
"\031\000\000\000\000\000\000\000" # Uses: 49375
"\374\377\377\377" # Uses: 48865
"\274\000\000\000" # Uses: 49022
"\377\377\377\377\377\377\377\377" # Uses: 49022
"\001\000\000\000\000\000\000\031" # Uses: 49524
"\011\000\000\000\000\000\000\000" # Uses: 48862
"\004name\004test\000\000\024\000\001" # Uses: 49472
"\0019" # Uses: 49322
"\026\000\000\000\000\000\000\000" # Uses: 49219
"\377q" # Uses: 49386
"\000\000\000E" # Uses: 49410
"\003www\006google\003com\000\000\001\000\001" # Uses: 48840
"\003wT\000\000\201\200\000\001" # Uses: 48838
"\001\000\000\000\000\000\000\000" # Uses: 48977
"\003www\006gomgle\003com\000\000\001\000\001" # Uses: 48785
"\000\000\000\000\000\000\346\356" # Uses: 48724
"\000\000\000\012" # Uses: 48768
"\376\377\377\370" # Uses: 48652
"\000\000\005\000\001" # Uses: 48883
"\002\000" # Uses: 48700
"\002\000\000\000\000\000\000\000" # Uses: 48648
"\004\000\000\000\000\000\000\000" # Uses: 48747
"\003\000T\000\000\201\200\000\001" # Uses: 48782
"\376\000\000\000\000\000\000\000" # Uses: 48012
"\000\000\000\000\000\000\000\021" # Uses: 48499
"\000\000\000\000" # Uses: 47737
"\003www\001\001\001\001\001\001\001\001\001\001\004name\004test\000\000\024\000\001" # Uses: 47405
"\033\000\000\000\000\000\000\000" # Uses: 47082
"\001\000\000\000\000\000\000\327" # Uses: 46476
"\000\000\000\000\000\000\001L" # Uses: 42756
"\010\000\000\000" # Uses: 41286
"\001\005" # Uses: 36377
"\000\000\000\000\000\000\000\000" # Uses: 35158
"\000\000\000\000\000\0133(" # Uses: 34393
"\000\000\000\006" # Uses: 29735
"\003\000\000\000" # Uses: 28022
###### End of recommended dictionary. ######
Done 24099615 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.ejF3vlDMUx corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.LJRbvqraef corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 122
```
#1498505	REDUCE cov: 100 ft: 240 corp: 56/860b lim: 4096 exec/s: 1498505 rss: 42Mb L: 30/132 MS: 1 CrossOver-
#1769542	NEW    cov: 100 ft: 244 corp: 57/916b lim: 4096 exec/s: 1769542 rss: 42Mb L: 56/132 MS: 2 ChangeByte-CopyPart-
#1790393	NEW    cov: 100 ft: 251 corp: 58/993b lim: 4096 exec/s: 1790393 rss: 42Mb L: 77/132 MS: 1 CopyPart-
#1829079	REDUCE cov: 100 ft: 251 corp: 58/986b lim: 4096 exec/s: 1829079 rss: 42Mb L: 70/132 MS: 1 EraseBytes-
#1871616	REDUCE cov: 100 ft: 251 corp: 58/974b lim: 4096 exec/s: 1871616 rss: 42Mb L: 58/132 MS: 2 ChangeBit-EraseBytes-
#1904538	REDUCE cov: 100 ft: 251 corp: 58/973b lim: 4096 exec/s: 1904538 rss: 42Mb L: 57/132 MS: 2 ShuffleBytes-EraseBytes-
#1937394	REDUCE cov: 100 ft: 251 corp: 58/970b lim: 4096 exec/s: 1937394 rss: 42Mb L: 53/132 MS: 1 EraseBytes-
#2057015	REDUCE cov: 100 ft: 251 corp: 58/968b lim: 4096 exec/s: 1028507 rss: 42Mb L: 55/132 MS: 1 EraseBytes-
#2097152	pulse  cov: 100 ft: 251 corp: 58/968b lim: 4096 exec/s: 1048576 rss: 42Mb
#2199006	REDUCE cov: 100 ft: 251 corp: 58/966b lim: 4096 exec/s: 1099503 rss: 42Mb L: 53/132 MS: 1 EraseBytes-
#2295028	NEW    cov: 101 ft: 252 corp: 59/971b lim: 4096 exec/s: 1147514 rss: 42Mb L: 5/132 MS: 2 EraseBytes-EraseBytes-
#2760334	NEW    cov: 101 ft: 259 corp: 60/1001b lim: 4096 exec/s: 1380167 rss: 42Mb L: 30/132 MS: 1 CopyPart-
#3123136	REDUCE cov: 101 ft: 259 corp: 60/1000b lim: 4096 exec/s: 1041045 rss: 42Mb L: 9/132 MS: 2 ShuffleBytes-EraseBytes-
#3399698	REDUCE cov: 101 ft: 259 corp: 60/999b lim: 4096 exec/s: 1133232 rss: 42Mb L: 8/132 MS: 2 ChangeByte-EraseBytes-
#4194304	pulse  cov: 101 ft: 259 corp: 60/999b lim: 4096 exec/s: 1048576 rss: 42Mb
#4321939	NEW    cov: 101 ft: 260 corp: 61/1029b lim: 4096 exec/s: 1080484 rss: 42Mb L: 30/132 MS: 1 CopyPart-
#4858210	NEW    cov: 101 ft: 261 corp: 62/1074b lim: 4096 exec/s: 1214552 rss: 42Mb L: 45/132 MS: 1 CopyPart-
#5416386	NEW    cov: 101 ft: 270 corp: 63/1119b lim: 4096 exec/s: 1083277 rss: 42Mb L: 45/132 MS: 1 CopyPart-
#5554212	REDUCE cov: 101 ft: 271 corp: 64/1164b lim: 4096 exec/s: 1110842 rss: 42Mb L: 45/132 MS: 1 CopyPart-
#6303695	REDUCE cov: 101 ft: 272 corp: 65/1233b lim: 4096 exec/s: 1050615 rss: 42Mb L: 69/132 MS: 3 ChangeByte-CopyPart-CrossOver-
#6417135	REDUCE cov: 101 ft: 272 corp: 65/1228b lim: 4096 exec/s: 1069522 rss: 42Mb L: 17/132 MS: 5 ChangeBinInt-CrossOver-CrossOver-ChangeByte-EraseBytes-
#6430797	REDUCE cov: 101 ft: 272 corp: 65/1227b lim: 4096 exec/s: 1071799 rss: 42Mb L: 68/132 MS: 2 CopyPart-EraseBytes-
#6454649	REDUCE cov: 101 ft: 272 corp: 65/1224b lim: 4096 exec/s: 1075774 rss: 42Mb L: 65/132 MS: 2 ShuffleBytes-EraseBytes-
#6535290	REDUCE cov: 101 ft: 272 corp: 65/1219b lim: 4096 exec/s: 1089215 rss: 42Mb L: 60/132 MS: 1 EraseBytes-
#6689636	REDUCE cov: 101 ft: 274 corp: 66/1279b lim: 4096 exec/s: 1114939 rss: 42Mb L: 60/132 MS: 1 CopyPart-
#7534915	REDUCE cov: 101 ft: 274 corp: 66/1277b lim: 4096 exec/s: 1076416 rss: 42Mb L: 28/132 MS: 4 ChangeBit-ChangeByte-InsertByte-EraseBytes-
#7536621	REDUCE cov: 101 ft: 274 corp: 66/1275b lim: 4096 exec/s: 1076660 rss: 42Mb L: 26/132 MS: 1 EraseBytes-
#7755362	REDUCE cov: 101 ft: 274 corp: 66/1274b lim: 4096 exec/s: 1107908 rss: 42Mb L: 52/132 MS: 1 EraseBytes-
#7774144	REDUCE cov: 101 ft: 274 corp: 66/1264b lim: 4096 exec/s: 1110592 rss: 42Mb L: 7/132 MS: 2 EraseBytes-EraseBytes-
#8332501	REDUCE cov: 101 ft: 274 corp: 66/1261b lim: 4096 exec/s: 1041562 rss: 42Mb L: 4/132 MS: 2 EraseBytes-ChangeBit-
#8388608	pulse  cov: 101 ft: 274 corp: 66/1261b lim: 4096 exec/s: 1048576 rss: 42Mb
#8963126	REDUCE cov: 101 ft: 274 corp: 66/1251b lim: 4096 exec/s: 995902 rss: 42Mb L: 5/132 MS: 5 EraseBytes-ChangeBit-PersAutoDict-EraseBytes-EraseBytes- DE: "\020\000\000 "-
#9823766	REDUCE cov: 101 ft: 274 corp: 66/1239b lim: 4096 exec/s: 982376 rss: 42Mb L: 3/132 MS: 5 ChangeBinInt-ChangeByte-EraseBytes-EraseBytes-EraseBytes-
#10962398	REDUCE cov: 101 ft: 274 corp: 66/1234b lim: 4096 exec/s: 996581 rss: 42Mb L: 18/132 MS: 2 ShuffleBytes-EraseBytes-
#11002555	REDUCE cov: 101 ft: 274 corp: 66/1231b lim: 4096 exec/s: 1000232 rss: 42Mb L: 15/132 MS: 2 ChangeBinInt-EraseBytes-
#11035632	REDUCE cov: 101 ft: 274 corp: 66/1228b lim: 4096 exec/s: 1003239 rss: 42Mb L: 12/132 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377\377\377\377\014"-
#11214835	REDUCE cov: 101 ft: 274 corp: 66/1227b lim: 4096 exec/s: 1019530 rss: 42Mb L: 11/132 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "\020\000\000 "-
#15473466	REDUCE cov: 101 ft: 274 corp: 66/1225b lim: 4096 exec/s: 1031564 rss: 42Mb L: 19/132 MS: 3 EraseBytes-ChangeBit-ChangeBit-
#15846476	REDUCE cov: 101 ft: 274 corp: 66/1222b lim: 4096 exec/s: 990404 rss: 42Mb L: 27/132 MS: 2 EraseBytes-ChangeBinInt-
#16055237	REDUCE cov: 101 ft: 274 corp: 66/1221b lim: 4096 exec/s: 1003452 rss: 42Mb L: 26/132 MS: 1 EraseBytes-
#16777216	pulse  cov: 101 ft: 274 corp: 66/1221b lim: 4096 exec/s: 986895 rss: 42Mb
#16972994	REDUCE cov: 101 ft: 274 corp: 66/1220b lim: 4096 exec/s: 998411 rss: 42Mb L: 4/132 MS: 2 ChangeBit-EraseBytes-
#21258037	REDUCE cov: 101 ft: 274 corp: 66/1218b lim: 4096 exec/s: 1012287 rss: 42Mb L: 20/132 MS: 3 InsertByte-ChangeBinInt-EraseBytes-
#25216101	NEW    cov: 101 ft: 282 corp: 67/1263b lim: 4096 exec/s: 1008644 rss: 42Mb L: 45/132 MS: 4 ChangeBinInt-CopyPart-CrossOver-CrossOver-
#33554432	pulse  cov: 101 ft: 282 corp: 67/1263b lim: 4096 exec/s: 986895 rss: 42Mb
#40125390	REDUCE cov: 101 ft: 282 corp: 67/1262b lim: 4096 exec/s: 978668 rss: 42Mb L: 20/132 MS: 4 ChangeByte-ShuffleBytes-ChangeBit-EraseBytes-
#42371998	REDUCE cov: 101 ft: 282 corp: 67/1258b lim: 4096 exec/s: 985395 rss: 42Mb L: 4/132 MS: 3 PersAutoDict-ChangeBit-EraseBytes- DE: "\020\000\000 "-
#44321374	REDUCE cov: 101 ft: 282 corp: 67/1257b lim: 4096 exec/s: 984919 rss: 42Mb L: 52/132 MS: 1 EraseBytes-
#46052706	REDUCE cov: 101 ft: 282 corp: 67/1255b lim: 4096 exec/s: 979844 rss: 42Mb L: 19/132 MS: 2 EraseBytes-ChangeBit-
#56000411	REDUCE cov: 101 ft: 282 corp: 67/1254b lim: 4096 exec/s: 982463 rss: 42Mb L: 21/132 MS: 5 EraseBytes-ChangeByte-ChangeBit-ChangeBit-CrossOver-
#56003674	REDUCE cov: 101 ft: 282 corp: 67/1253b lim: 4096 exec/s: 982520 rss: 42Mb L: 20/132 MS: 3 ChangeBinInt-EraseBytes-CrossOver-
#56022850	REDUCE cov: 101 ft: 282 corp: 67/1252b lim: 4096 exec/s: 982857 rss: 42Mb L: 19/132 MS: 1 EraseBytes-
#56025881	REDUCE cov: 101 ft: 282 corp: 67/1251b lim: 4096 exec/s: 982910 rss: 42Mb L: 18/132 MS: 1 EraseBytes-
#58548806	REDUCE cov: 101 ft: 282 corp: 67/1249b lim: 4096 exec/s: 992352 rss: 42Mb L: 9/132 MS: 5 ChangeASCIIInt-InsertByte-EraseBytes-EraseBytes-CrossOver-
#58682432	REDUCE cov: 101 ft: 282 corp: 67/1248b lim: 4096 exec/s: 994617 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#58958534	REDUCE cov: 101 ft: 282 corp: 67/1246b lim: 4096 exec/s: 982642 rss: 42Mb L: 6/132 MS: 1 EraseBytes-
#61929123	REDUCE cov: 101 ft: 282 corp: 67/1245b lim: 4096 exec/s: 983001 rss: 42Mb L: 19/132 MS: 4 CrossOver-ShuffleBytes-ChangeBinInt-EraseBytes-
#62226317	REDUCE cov: 101 ft: 289 corp: 68/1372b lim: 4096 exec/s: 987719 rss: 42Mb L: 127/132 MS: 4 InsertRepeatedBytes-CopyPart-ChangeBit-ChangeByte-
#62274989	NEW    cov: 101 ft: 290 corp: 69/1566b lim: 4096 exec/s: 988491 rss: 42Mb L: 194/194 MS: 2 ChangeBinInt-CopyPart-
#62276606	REDUCE cov: 101 ft: 290 corp: 69/1502b lim: 4096 exec/s: 988517 rss: 42Mb L: 130/132 MS: 2 CopyPart-EraseBytes-
#62386395	REDUCE cov: 101 ft: 290 corp: 69/1497b lim: 4096 exec/s: 990260 rss: 42Mb L: 122/132 MS: 4 ChangeBinInt-InsertByte-InsertByte-EraseBytes-
#62451061	REDUCE cov: 101 ft: 290 corp: 69/1489b lim: 4096 exec/s: 991286 rss: 42Mb L: 114/132 MS: 1 EraseBytes-
#63038706	REDUCE cov: 101 ft: 290 corp: 69/1477b lim: 4096 exec/s: 984979 rss: 42Mb L: 118/132 MS: 3 CopyPart-ShuffleBytes-EraseBytes-
#67083077	REDUCE cov: 101 ft: 292 corp: 70/1591b lim: 4096 exec/s: 986515 rss: 42Mb L: 114/132 MS: 1 ChangeBit-
#67108864	pulse  cov: 101 ft: 292 corp: 70/1591b lim: 4096 exec/s: 986895 rss: 42Mb
#67406463	REDUCE cov: 101 ft: 308 corp: 71/1705b lim: 4096 exec/s: 991271 rss: 42Mb L: 114/132 MS: 1 ShuffleBytes-
#67811469	REDUCE cov: 101 ft: 309 corp: 72/1819b lim: 4096 exec/s: 982774 rss: 42Mb L: 114/132 MS: 1 CopyPart-
#73478445	REDUCE cov: 101 ft: 309 corp: 72/1816b lim: 4096 exec/s: 992951 rss: 42Mb L: 115/132 MS: 1 EraseBytes-
#76352811	REDUCE cov: 101 ft: 309 corp: 72/1815b lim: 4096 exec/s: 991594 rss: 42Mb L: 114/132 MS: 1 EraseBytes-
#87012384	REDUCE cov: 101 ft: 309 corp: 72/1814b lim: 4096 exec/s: 988777 rss: 42Mb L: 18/132 MS: 3 ChangeBinInt-ShuffleBytes-EraseBytes-
#105149679	REDUCE cov: 101 ft: 309 corp: 72/1813b lim: 4096 exec/s: 991978 rss: 42Mb L: 4/132 MS: 5 EraseBytes-ChangeBit-ChangeBit-InsertByte-ChangeBit-
#112593073	REDUCE cov: 101 ft: 309 corp: 72/1812b lim: 4096 exec/s: 987658 rss: 42Mb L: 4/132 MS: 4 ChangeByte-EraseBytes-ShuffleBytes-CrossOver-
#119506133	DONE   cov: 101 ft: 309 corp: 72/1812b lim: 4096 exec/s: 987653 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\014" # Uses: 2716816
"\020\000\000 " # Uses: 2812215
"\021\000\000\000\000\000\000\000" # Uses: 2714883
"\000\000\000\000" # Uses: 2810894
###### End of recommended dictionary. ######
Done 119506133 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.LJRbvqraef corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.rFxlgqyNjT corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\007" # Uses: 854
"\007\000" # Uses: 907
"\377\377\377\377\377\377\377\003" # Uses: 859
"\377I" # Uses: 915
"\307\000\000\000\000\000\000\000" # Uses: 857
"\001\000\000\005" # Uses: 892
"\000\000\370\377" # Uses: 857
"\001\000\000\000\000\000\000\020" # Uses: 811
"\377\377\377:" # Uses: 788
"\006\000\000\000\000\000\000\000" # Uses: 822
"refresh" # Uses: 873
"\031\000\000\000\000\000\000\000" # Uses: 730
"\000\000\000\376" # Uses: 778
"5\000\000\000\000\000\000\000" # Uses: 755
"+\000\000\000" # Uses: 715
"\001\000\000\022" # Uses: 703
"\006\000" # Uses: 639
"\024\000\000\000" # Uses: 645
"\237\002\000\000\000\000\000\000" # Uses: 679
"\200\000\000\000\000\000\000\001" # Uses: 659
"\000\000\000\000\001\000\000\000" # Uses: 663
"J\000\000\000" # Uses: 666
"\377\377\377\377\377\377\377\036" # Uses: 586
"\001\035" # Uses: 640
"\001-" # Uses: 584
"\377\377" # Uses: 595
"I\002\000\000\000\000\000\000" # Uses: 550
"\001\001\000\000" # Uses: 545
"%\001\000\000\000\000\000\000" # Uses: 563
"9\000" # Uses: 554
"I\000" # Uses: 504
"\001\000\000\000\000\000\000\015" # Uses: 566
"\000\000\000\000\000\000\000\237" # Uses: 508
"\225\000\000\000\000\000\000\000" # Uses: 464
"\001\000\000\000\000\000\000\353" # Uses: 464
"\377\010" # Uses: 496
"r\000\000\000\000\000\000\000" # Uses: 440
"\023\000\000\000" # Uses: 478
"\276\000" # Uses: 442
"\001\000\000S" # Uses: 450
"\016\377\377\377\377\377\377\377" # Uses: 449
"-\000\000\000\000\000\000\000" # Uses: 406
"\000\032" # Uses: 411
"\001\000\000\355" # Uses: 396
"\377\006\004\022" # Uses: 377
"\231\002\000\000\000\000\000\000" # Uses: 353
"R\000\000\000" # Uses: 302
"'\000" # Uses: 296
"E\000\000\000\000\000\000\000" # Uses: 312
"\011\000" # Uses: 300
"\377\006" # Uses: 275
"\030\000" # Uses: 286
"\030\000\000\000" # Uses: 244
"\000\000\000\361" # Uses: 245
"\023\374\367\377" # Uses: 229
"\365\000" # Uses: 224
"\031\000" # Uses: 237
"\377\000" # Uses: 243
"4\000\000\000" # Uses: 263
"\000\000\000\000\000\000\000\004" # Uses: 199
"\343\002\000\000\000\000\000\000" # Uses: 213
"\000\000\000\000\000\000\0007" # Uses: 193
"\001\000\000\021" # Uses: 209
"\"\000\000\000" # Uses: 182
"N\000" # Uses: 172
"n\000" # Uses: 193
"?\000\000\000\000\000\000\000" # Uses: 148
"\001\375" # Uses: 123
"\000\000\000\000\000\000\000\022" # Uses: 131
"\377\377\377\377\377\377\377\030" # Uses: 142
"\377_\376\377" # Uses: 94
"\377\373cc" # Uses: 99
"\376\377\377\377\377\377\377\017" # Uses: 71
"N\000\000\000" # Uses: 79
"\000\361\000\000" # Uses: 52
",\001\000\000\000\000\000\000" # Uses: 26
"\006\000\000\000" # Uses: 39
":method" # Uses: 18
###### End of recommended dictionary. ######
Done 1511920 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.rFxlgqyNjT corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.qq46BWvKCT corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\027" # Uses: 217
"\002\000\000\000" # Uses: 214
":\000\000\000\000\000\000\000" # Uses: 183
"set-cookie" # Uses: 223
" :       \006\006\006\006\006\006\000" # Uses: 200
"1        \006\006\006\006\006\006\006" # Uses: 214
"\000\011" # Uses: 194
"\006\006\006\006\006\025" # Uses: 196
"\001\000\0007" # Uses: 183
"\001\000\000\035" # Uses: 185
"\001\000\000\000\000\000\000\006" # Uses: 204
"\006\006\006\006  " # Uses: 196
"\006\006\006\006\006\006" # Uses: 187
"8\000\000\000" # Uses: 190
"\006\000\000\000\000\000\000\000" # Uses: 191
"         \006\006\006\006\006\006\006" # Uses: 165
"\377\377" # Uses: 178
"\001\005" # Uses: 180
"\001\256" # Uses: 173
"\377\377\377\377\377\006\012\373" # Uses: 175
"\220\000\000\000" # Uses: 144
"\025\025\022\025\025" # Uses: 164
"\000\000\000S" # Uses: 177
"\013\000\000\000\000\000\000\000" # Uses: 189
"\006\006\016\006\006\006" # Uses: 179
" \000\000\000\000\000\000\000" # Uses: 151
"\011\000\000\000" # Uses: 174
"\001\000\000\000\000\000" # Uses: 155
"\012\012\012\012\012\012\012\012\012\012" # Uses: 137
"         \240      " # Uses: 153
"\377\006" # Uses: 132
")\000" # Uses: 159
"\300\000\000\000\000\000\000\000" # Uses: 143
"     \006\006\006\006\006\006\000\000\000\027\027" # Uses: 159
"\003\000" # Uses: 140
" 2              " # Uses: 148
"\001\000\000\021" # Uses: 120
"\376\377\377\377\377\377\377\037" # Uses: 108
"\000\000\000\000\0001\231\220" # Uses: 108
"\377\377\377\377\377\377\377\014" # Uses: 124
"\006\001    " # Uses: 120
"\017\000\000\000" # Uses: 122
"\010\000\000\000" # Uses: 92
"\001\000\000\000\000\000\000\001" # Uses: 107
"\006\000" # Uses: 101
"cookie" # Uses: 102
"\000\000\000\000\000\000\0007" # Uses: 98
"\377\377\377\377\377\377\377\011" # Uses: 112
"\377H" # Uses: 94
"\200\377\377\377\377\377\377\370" # Uses: 91
"      \006\006\006\006\006\006\006\006\006\015" # Uses: 99
"\000\000\000\000\000\000\000\020" # Uses: 97
"\016\006\006\006\006\006" # Uses: 104
"\026\000\000\000\000\000\000\000" # Uses: 83
"\025\025\025\025\025" # Uses: 105
"\000\000\000\035" # Uses: 76
"\001\000\000\000\000\000\000\355" # Uses: 68
"TUUUUUU\005" # Uses: 73
"+\000\000\000\000\000\000\000" # Uses: 93
"\000\000\000\000\000\000\000\036" # Uses: 59
"\377\377\377\002" # Uses: 68
"         \006\006\006\006\006\006 " # Uses: 64
"l\000" # Uses: 77
"\375\000\000\000" # Uses: 65
"\037\377\377\377\377\377\377\377" # Uses: 62
" \000\000\000    \006\006\006\006\006\006\006\006" # Uses: 66
"\377\377\377\377\377\377\377?" # Uses: 49
"\025\025\0256\025" # Uses: 58
"\006\237\237\237\237\377" # Uses: 66
"\030\030\000\016\006\006\001\000" # Uses: 59
"\001\000\000\000\000\000\000\014" # Uses: 59
"\012\000" # Uses: 36
"\001t]\027E\321t]" # Uses: 26
"\000\000\000\013" # Uses: 17
"  (   \006\006\006\006\006\006\000\000\000\027" # Uses: 7
"\006UUUUUUU" # Uses: 11
"\001\000\014\260" # Uses: 1
"\030\030\030\000\016\006\006\001" # Uses: 1
###### End of recommended dictionary. ######
Done 1384405 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.qq46BWvKCT corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.WUk4cHZNWu corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\000" # Uses: 931
"'\000\000\000\000\000\000\000" # Uses: 909
"\000\000\000\000\000\000\001\351" # Uses: 907
"T\377L\000" # Uses: 958
"\231\377" # Uses: 888
"\0019" # Uses: 897
"\377\377\377\377\377\377\377\017" # Uses: 872
"\244\000\000\000\000\000\000\000" # Uses: 910
"\377\377\003\000" # Uses: 846
"+\000\000\000\000\000\000\000" # Uses: 917
"\007\000\000\000\000\000\000\000" # Uses: 873
"\006UUUUUUU" # Uses: 814
"\377\377\377\377\377\377\377\202" # Uses: 880
"\377\377\001\366" # Uses: 849
"(\342" # Uses: 879
"\007\000\000\000" # Uses: 873
"\000\011" # Uses: 875
"\011\000\000\000" # Uses: 844
"\001\000\000\000\000\000\000\000" # Uses: 841
"{\000\000\000\000\000\000\000" # Uses: 860
"\377\005" # Uses: 809
"\377\377\011\000" # Uses: 844
"\000\000n\000" # Uses: 768
"\230\000\000\000\000\000\000\000" # Uses: 762
"\003\010" # Uses: 828
"\357JK\000" # Uses: 817
"\000\000\000\000\000\000\000\350" # Uses: 712
"\325\003\006\000" # Uses: 780
"\000\000\012\220" # Uses: 731
"\001\005" # Uses: 743
"\011\007" # Uses: 730
"\000\000\000\000\000\000\000\343" # Uses: 744
"\020\000\000\000" # Uses: 697
"i\000\000\000\000\000\000\000" # Uses: 692
"\001\000\000\000\000\000\000@" # Uses: 650
"\224\000" # Uses: 671
"\001\000\000\000\000\000\000\210" # Uses: 677
"\206\000\000\000\000\000\000\000" # Uses: 638
"\377\377\377\377" # Uses: 632
"\001\000\000\000\000\000\013:" # Uses: 576
"\001\001\017\377" # Uses: 612
"4\000\000\000\000\000\000\000" # Uses: 637
" \001" # Uses: 606
"\004\000\000\000\000\000\000\000" # Uses: 558
"\313\011\016\000" # Uses: 540
"\346\007" # Uses: 580
"\000\000\000\011" # Uses: 545
"\001\377\377r" # Uses: 546
"\"\000\000\000\000\000\000\000" # Uses: 561
"g\000\000\000\000\000\000\000" # Uses: 530
"\377\377\377\007" # Uses: 529
"4\011\000\000" # Uses: 454
"\347\000" # Uses: 455
"\267L" # Uses: 483
"\377\377\377\377\377\377\377\037" # Uses: 465
"\023\000\000\000\000\000\000\000" # Uses: 441
"\010\000\000\000\000\000\000\000" # Uses: 445
"\012\000\000\000" # Uses: 436
"\377\377\377\024" # Uses: 388
"\000\007\376\004" # Uses: 370
"\001\000\000\000\000\000\003\253" # Uses: 369
"\321\000\000\000\000\000\000\000" # Uses: 333
"\226\001" # Uses: 279
"\377\377\377\377\377\377\377\001" # Uses: 267
"\001\000\000\000\000\000\013\263" # Uses: 278
"\000\000\000\000\000\000\000\012" # Uses: 199
"H\000\000\000" # Uses: 180
"\377\377\377\377\377\377\001\376" # Uses: 199
"X;u\000" # Uses: 204
"\377\004\377\306" # Uses: 202
"\012\252\252\252\252\252\252\252" # Uses: 97
"\001\000\000\000\000\000\000D" # Uses: 78
"\000\000\000\000\000\000\000)" # Uses: 75
"\001\000\000\000\000\000\000\001" # Uses: 72
"\377\377\377\377\377\377\377\012" # Uses: 73
"\005\000\000\000\000\000\000\000" # Uses: 69
"\001\015" # Uses: 63
"r\012\000\000\000\000\000\000" # Uses: 2
###### End of recommended dictionary. ######
Done 1392930 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.WUk4cHZNWu corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.j15erh9bqR corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\036" # Uses: 499
"\001r" # Uses: 477
"\000\000\000\026" # Uses: 478
"2\000\000\000" # Uses: 480
"\001\000\000\000\000\000\000#" # Uses: 477
"\000\000\000\000\000\000\000\024" # Uses: 485
"\377\377\377\377\377\377\000\300" # Uses: 465
"\377\377\377\377\377\377\377\025" # Uses: 455
"\000\000\000\000\000\000\000\031" # Uses: 411
"\000\000\000\000\000\000\000\022" # Uses: 454
"3\002\000\000\000\000\000\000" # Uses: 487
"\377\377\003r" # Uses: 434
"\000\000\010\261" # Uses: 434
"R\000\000\000\000\000\000\000" # Uses: 440
"\023\000\000\000\000\000\000\000" # Uses: 417
"\001\"" # Uses: 419
")\000\000\000\000\000\000\000" # Uses: 393
"UTH\000" # Uses: 390
"\0179" # Uses: 417
"\327\003\000\000\000\000\000\000" # Uses: 399
"j\000\000\000\000\000\000\000" # Uses: 377
"\377\022" # Uses: 333
"\0235" # Uses: 344
"\000\000\000\000\000\000\000\035" # Uses: 386
"\354\000" # Uses: 336
"\001\000\000\000\000\000\000\015" # Uses: 354
"\024\004\000\000" # Uses: 351
"\006\000\000\000" # Uses: 338
"\010\000\000\000\000\000\000\000" # Uses: 327
"\377GTT" # Uses: 362
"\000\022" # Uses: 329
"\032\000\000\000" # Uses: 328
"\003\342" # Uses: 331
"\377\377\377\377\377\377\377\376" # Uses: 302
"{\012\000\000\000\000\000\000" # Uses: 302
"\031\000\000\000" # Uses: 356
"\220\000\000\000\000\000\000\000" # Uses: 294
"\005^" # Uses: 320
"\227\022\000\000" # Uses: 286
"\377\377" # Uses: 289
"\011\007" # Uses: 268
"\377\377\377\377\377\377\377\217" # Uses: 247
"a\000\000\000\000\000\000\000" # Uses: 291
"\005\261" # Uses: 230
"c\004" # Uses: 269
"\377\377\005\000" # Uses: 245
"\000\000\000\006" # Uses: 238
"\000\003" # Uses: 210
"\021\313" # Uses: 238
"\001\000\000\000\000\000\0005" # Uses: 218
"O\002\000\000\000\000\000\000" # Uses: 218
"VUUUUUU\005" # Uses: 178
"\001\005\000\000" # Uses: 176
"\"\000\000\000\000\000\000\000" # Uses: 177
"\233\000\000\000\000\000\000\000" # Uses: 180
"\377\377\377)" # Uses: 163
"\377\000\000\000" # Uses: 155
"\001\000\000\000\000\000\000\010" # Uses: 165
"\377\377\377\001" # Uses: 149
"\357\000" # Uses: 149
"\001\000\000\000\000\000\000\005" # Uses: 118
"\0024" # Uses: 122
"\000\000\000\010" # Uses: 120
"\332\005\000\000" # Uses: 115
"\000\000\000\000\000\000\005\307" # Uses: 121
"\250\000\000\000" # Uses: 106
"\252\000\000\000\000\000\000\000" # Uses: 115
"\000\000\000\000\000\000\000\212" # Uses: 87
"\027\000\000\000\000\000\000\000" # Uses: 77
"\253\252\252\252\252\252\252\002" # Uses: 75
"\243\000" # Uses: 68
"\000\000\000\000\000\000\000@" # Uses: 54
"\001\000,T" # Uses: 23
"\004\366" # Uses: 36
"\001\000\000\000\000\000\000\003" # Uses: 28
"\377\377\377\010" # Uses: 20
"\000\000\000\000\000\000\000[" # Uses: 13
"\001\000\003\277" # Uses: 15
###### End of recommended dictionary. ######
Done 2844969 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.j15erh9bqR corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.jJpcfbhhnO corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#9049126	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95253 rss: 42Mb L: 315/3263 MS: 4 ChangeByte-ChangeBinInt-PersAutoDict-EraseBytes- DE: "\377|"-
#9054850	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95314 rss: 42Mb L: 313/3263 MS: 4 ChangeBit-EraseBytes-InsertByte-CrossOver-
#9069876	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95472 rss: 42Mb L: 306/3263 MS: 1 EraseBytes-
#9097708	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95765 rss: 42Mb L: 46/3263 MS: 2 EraseBytes-ChangeASCIIInt-
#9213739	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 94987 rss: 42Mb L: 12/3263 MS: 1 EraseBytes-
#9387931	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95795 rss: 42Mb L: 42/3263 MS: 2 EraseBytes-CopyPart-
#9530494	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95304 rss: 42Mb L: 311/3263 MS: 3 EraseBytes-ChangeByte-CopyPart-
#9545175	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95451 rss: 42Mb L: 329/3263 MS: 1 EraseBytes-
#9566376	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95663 rss: 42Mb L: 311/3263 MS: 1 EraseBytes-
#9676144	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95803 rss: 42Mb L: 108/3263 MS: 3 PersAutoDict-CopyPart-EraseBytes- DE: "\377\377\377\377"-
#9681450	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95855 rss: 42Mb L: 308/3263 MS: 1 EraseBytes-
#9741263	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95502 rss: 42Mb L: 327/3263 MS: 3 ChangeBit-CopyPart-EraseBytes-
#9790084	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95981 rss: 42Mb L: 323/3263 MS: 1 EraseBytes-
#9832645	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95462 rss: 42Mb L: 56/3263 MS: 1 EraseBytes-
#10082622	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96024 rss: 42Mb L: 304/3263 MS: 2 ChangeByte-EraseBytes-
#10159658	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95845 rss: 42Mb L: 304/3263 MS: 1 EraseBytes-
#10219424	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95508 rss: 42Mb L: 53/3263 MS: 1 EraseBytes-
#10308876	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95452 rss: 42Mb L: 133/3263 MS: 2 EraseBytes-CrossOver-
#10415102	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95551 rss: 42Mb L: 310/3263 MS: 1 EraseBytes-
#10660831	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96043 rss: 42Mb L: 43/3263 MS: 4 ShuffleBytes-ChangeBit-ChangeASCIIInt-EraseBytes-
#10727857	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95784 rss: 42Mb L: 306/3263 MS: 1 EraseBytes-
#10730068	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95804 rss: 42Mb L: 308/3263 MS: 1 EraseBytes-
#10817365	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95728 rss: 42Mb L: 2002/3263 MS: 2 CrossOver-EraseBytes-
#10909823	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95700 rss: 42Mb L: 318/3263 MS: 3 CopyPart-CopyPart-EraseBytes-
#10913829	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95735 rss: 42Mb L: 637/3263 MS: 1 EraseBytes-
#11123655	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95893 rss: 42Mb L: 636/3263 MS: 1 EraseBytes-
#11129592	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95944 rss: 42Mb L: 304/3263 MS: 2 EraseBytes-CopyPart-
#11182330	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96399 rss: 42Mb L: 25/3263 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#11186861	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96438 rss: 42Mb L: 23/3263 MS: 1 EraseBytes-
#11230906	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95990 rss: 42Mb L: 21/3263 MS: 5 ChangeBit-ChangeBinInt-ChangeASCIIInt-InsertByte-EraseBytes-
#11234677	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96022 rss: 42Mb L: 302/3263 MS: 1 EraseBytes-
#11254149	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96189 rss: 42Mb L: 20/3263 MS: 2 EraseBytes-CopyPart-
#11327001	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95991 rss: 42Mb L: 300/3263 MS: 2 CopyPart-EraseBytes-
#11357169	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96247 rss: 42Mb L: 1843/3263 MS: 3 ShuffleBytes-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\006"-
#11372210	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96374 rss: 42Mb L: 319/3263 MS: 1 EraseBytes-
#11410766	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95888 rss: 42Mb L: 317/3263 MS: 1 EraseBytes-
#11480169	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96472 rss: 42Mb L: 21/3263 MS: 3 EraseBytes-ChangeByte-CopyPart-
#11542710	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96189 rss: 42Mb L: 302/3263 MS: 1 EraseBytes-
#11582829	REDUCE cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 96523 rss: 42Mb L: 1819/3263 MS: 4 ChangeASCIIInt-EraseBytes-CrossOver-InsertRepeatedBytes-
#11607214	DONE   cov: 133 ft: 571 corp: 148/21Kb lim: 4096 exec/s: 95927 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 29737
"\377\377\377\377\377\377\377\026" # Uses: 28466
"\000\000\000\000\000\000\000\006" # Uses: 28874
"\001\000" # Uses: 29734
"\377\377\377\000" # Uses: 29745
"\377\377\377\377\377\377\377\377" # Uses: 28483
"\001\000\000\003" # Uses: 29742
"\000\000\000\000\000\000\000\000" # Uses: 28576
"\376\377\376\277" # Uses: 29571
"\000\000\000\000" # Uses: 29838
"\000\000\000\200\000\000\000\000" # Uses: 28209
"\001\034" # Uses: 29859
"\377\377\377\377\377\377\377\021" # Uses: 28227
"\377\012" # Uses: 29750
"\377\377\377\035" # Uses: 29586
"\377\377\377\377\377\377D\021" # Uses: 28367
"\000\031" # Uses: 29612
"\000\000\000\027" # Uses: 29346
"\377\377\377\377\377\377\377\023" # Uses: 27770
"\377\377\377\377\377\377\377\017" # Uses: 27745
"\001\000\000\000\000\000\000\000" # Uses: 27580
"\000\000\000\000\000\000\000\013" # Uses: 27736
"\207\000" # Uses: 29089
"\000\000\000\000\000\000\000\010" # Uses: 27459
"\377|" # Uses: 29062
"\001\000\000\015" # Uses: 28816
"\011\000\000\000" # Uses: 28693
"-\000" # Uses: 28540
"\000\000\000\000\000\005oP" # Uses: 26522
"\000\000\000\000\000\000\000\034" # Uses: 26435
"\001\000\000\033" # Uses: 27669
"\377\377\377\377\377\377\377K" # Uses: 25582
"4\000\000\000\000\000\000\000" # Uses: 25042
"\377\377\377\377\377\377\377\015" # Uses: 25160
"\001\023" # Uses: 23407
"\003\000\000\000\000\000\000\000" # Uses: 18293
"\006\000\000\000" # Uses: 6683
###### End of recommended dictionary. ######
Done 11607214 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.jJpcfbhhnO corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.Py2exWHcTx corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 123
```
"proxy-authent-authe" # Uses: 383
"\001\003" # Uses: 356
"proie" # Uses: 356
"ski" # Uses: 351
"set-cookiet-cooki" # Uses: 342
"trattttttttttttttt" # Uses: 368
"\001\000\000\000\000\000\000\007" # Uses: 354
"\000\000\000\001" # Uses: 356
"content-le1ngth" # Uses: 343
"\011\000\000\000" # Uses: 332
"(\250\023\343" # Uses: 324
"trzansfer-encoding" # Uses: 333
"conv" # Uses: 319
"\342\023\250(" # Uses: 293
"proxyic#aue" # Uses: 312
"\001\000\000\000\000\000\000d" # Uses: 343
"\001\007" # Uses: 292
"proxy-authentic#ate" # Uses: 326
"\005\000" # Uses: 334
"\377\377\377\377\377\377\377\011" # Uses: 310
"\006\000" # Uses: 292
"x\000\000\000\000\000\000\000" # Uses: 288
"loc`tion" # Uses: 310
"\377\020" # Uses: 282
"enpie" # Uses: 279
"\377\377\377\221" # Uses: 247
"convent-length" # Uses: 245
"\000n\263\344S\006\353>" # Uses: 252
"\377\377\377\377\377\377\377\003" # Uses: 243
"content-lengthent" # Uses: 227
"content-lenticate" # Uses: 252
"\001\000\000\006" # Uses: 284
"proxy-iuthent-authe" # Uses: 250
"7\000\000\000\000\000\000\000" # Uses: 231
"proxy-authe" # Uses: 242
"convej" # Uses: 256
"sngt" # Uses: 250
"proxroxyroxate" # Uses: 249
"ki!" # Uses: 233
"f\345m," # Uses: 233
"convenlt-lengt" # Uses: 240
"\377\377\377\377\377\377\377\376" # Uses: 218
"UUUUUUU\005" # Uses: 225
"prate" # Uses: 187
"setmcookie" # Uses: 180
"9\000\000\000\000\000\000\000" # Uses: 198
"proxy-#uthentic#ate" # Uses: 198
"proxy-authentuthent" # Uses: 171
"bas2c" # Uses: 170
"\376\377\377\367" # Uses: 191
"kie" # Uses: 186
"\201\377\377\377" # Uses: 184
"proxy-authentia#aoe" # Uses: 153
"\034\274\222\014" # Uses: 166
"\001\000\000\007" # Uses: 176
"\377\377\377\034" # Uses: 153
"proxy-authentte$sic" # Uses: 147
"\001\200" # Uses: 126
"\343\342%\354" # Uses: 149
"rnsfer-e" # Uses: 147
"\377\377\377\377\377\377\377v" # Uses: 148
"\377\377\377\004" # Uses: 108
"proxy-authentic#" # Uses: 94
"\012\252\252\252\252\252\252\252" # Uses: 109
"\006UUUUUUU" # Uses: 101
"\001\000\000\012" # Uses: 92
"convejt" # Uses: 78
"\003\000\000\000\000\000\000\000" # Uses: 112
"\377\377\377\377\377\377\377\002" # Uses: 81
"py-authentr" # Uses: 67
"skv" # Uses: 69
"tra" # Uses: 59
"proxy-au" # Uses: 57
"conv-lengt" # Uses: 52
"\003\000\000\000" # Uses: 40
"\377\377\377\377\377\377\377\023" # Uses: 35
"cops" # Uses: 22
"skiee" # Uses: 10
###### End of recommended dictionary. ######
Done 1235920 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.Py2exWHcTx corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.b3ekIM1JaX corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\003" # Uses: 964
"\025\000\000\000\000\000\000\000" # Uses: 918
"3\001\000\000" # Uses: 900
"\377\377\377\377\377\377\000\000" # Uses: 855
": H0 \243OK" # Uses: 821
"\001\000\000\000\000\000\000\014" # Uses: 793
"hh: 2" # Uses: 858
"944\377\02330\3441\377\377en04tg0 OK" # Uses: 776
"\004p!\007" # Uses: 779
"\377\212B\217" # Uses: 791
"\377\377\000," # Uses: 799
"\377\377\377\377\377\377\001A" # Uses: 751
"33333&5" # Uses: 728
"H0 5aJN       0     \377" # Uses: 661
"-45p00" # Uses: 649
"1000 O\364-:" # Uses: 689
"\377\377\006\330" # Uses: 627
"\"\"n" # Uses: 577
"http://foo/\377\377\377\377\377\377\377\010\377\377\001\002\377\377\366\374te\377\377\366\374tenT" # Uses: 526
"\001 1" # Uses: 546
"\0013 http\376\377\377 :" # Uses: 589
"\013\014  \013#a" # Uses: 576
"\376\377\377\377\377\377\377\003" # Uses: 567
"z+\000\001" # Uses: 540
"http://foo/bar\366\374" # Uses: 488
"3333333" # Uses: 519
"\013\014i\032ten:" # Uses: 505
"\034\000\000\000\000\000\000\000" # Uses: 507
"%\316" # Uses: 478
"\312\000\000\000\000\000\000\000" # Uses: 493
"1\032" # Uses: 484
"\377\377\377\377\377\377\377f" # Uses: 406
":tt627\373 Mov\377:" # Uses: 432
"\0013 http\376\377\377 w" # Uses: 400
"6\367\376\216" # Uses: 410
"http6aveli" # Uses: 372
"ove+" # Uses: 450
"\320\007\000\000" # Uses: 430
"$\244" # Uses: 413
"tp://f\212/f\212\212\212\212\212\377\377\377\377\377\377\357\023=\344\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377e\377\377\"\243: 2" # Uses: 321
"http3aveli" # Uses: 336
"\013\014i\032t: ." # Uses: 345
"lllll" # Uses: 391
"\347-45pH" # Uses: 325
"M\010\000\000\000\000\000\000" # Uses: 330
"\377\377\377\010" # Uses: 343
"\377\377\377\377\377\377\377_" # Uses: 318
":tt627\373 Move+" # Uses: 308
"-9\22200" # Uses: 301
"\377\377\377\377\377\377\377u" # Uses: 289
"h05+++++++ttpM" # Uses: 280
"\377\377\000." # Uses: 257
"\000\000\000\000\000\000\000\011" # Uses: 242
"cattp" # Uses: 258
"\273\013" # Uses: 259
"http:/\311f\212\212\212\212\212\377\377\377\377\377\377\357\023=r\344\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377e\377\377\"\243: 1" # Uses: 209
"\000\000\000\026" # Uses: 232
"\002\336" # Uses: 255
"\014\013" # Uses: 222
"\013\014          d}  )8" # Uses: 207
"+P/n:" # Uses: 219
"\001\000\001/" # Uses: 189
"\377\377\377\377\377\377\377\230" # Uses: 207
"\027\000\000\000" # Uses: 200
"ttp\376\377\377\377\377" # Uses: 188
":tt627\373 Mov::" # Uses: 176
"\021\213-\307" # Uses: 157
"33333x  x" # Uses: 181
"\001." # Uses: 166
"\013 \013               nH" # Uses: 186
"catt2" # Uses: 145
"\013\014          d}  )4" # Uses: 131
"\321\007" # Uses: 128
"httpoo/bar\377" # Uses: 112
"\002\377\377\377\377\377\377\377" # Uses: 89
"\032}\022\334" # Uses: 95
"8:" # Uses: 36
"htT1.1 30\261M" # Uses: 16
###### End of recommended dictionary. ######
Done 2706191 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.b3ekIM1JaX corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.7CO8FAeebu corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000" # Uses: 1607
"\001\000\000\000\000\000\000\001" # Uses: 1522
"\030X:l" # Uses: 1541
"\253\252\252\252\252\252\252\012" # Uses: 1588
"\0361\026\314" # Uses: 1463
"\257\000\000\000\000\000\000\000" # Uses: 1453
"\005\000" # Uses: 1450
"A6" # Uses: 1400
"\377\377\377\377\377\377\377\006" # Uses: 1382
"\000\000\000\005" # Uses: 1458
"\005UUUUUUU" # Uses: 1348
"\377\377\377\234" # Uses: 1381
"\344\210\016\353" # Uses: 1305
"\000\000\000\000\000\000\000\010" # Uses: 1334
"\354\033\026B" # Uses: 1301
"\001\000\000\000\000\000\001\000" # Uses: 1259
"}\000\000\000\000\000\000\000" # Uses: 1261
"O\230\240!" # Uses: 1086
"\252\253\000\210" # Uses: 1121
"\234\377\377\377" # Uses: 1095
"'1" # Uses: 1105
"\377\377\376\235" # Uses: 1105
"\374\000\000\000\000\000\000\000" # Uses: 1001
"\177[\006\025" # Uses: 1068
"A\011\011/\011\011\011\011\011\0119\366\011\011\011\011\011$" # Uses: 995
"\024\015\241\252" # Uses: 1056
"\265Rc;" # Uses: 1038
"&\000\000\000\000\000\000\000" # Uses: 903
"f\003\000\000\000\000\000\000" # Uses: 975
"\252\223\204/" # Uses: 877
"\004\000\000\000" # Uses: 910
"\377\377\377\377\377\377\377\017" # Uses: 869
"4444444P/100 OK" # Uses: 898
"\242\003\000\000\000\000\000\000" # Uses: 871
"\335x\367)" # Uses: 859
"nt-P82.1 200 OK" # Uses: 863
"\377\366" # Uses: 784
"1\302" # Uses: 798
"0\302" # Uses: 766
"IOV\242" # Uses: 744
"\001\011\011hunked" # Uses: 713
"\001\000\000\001" # Uses: 703
"\314lU4" # Uses: 670
"A\011\011\011\011\011\011\011\011\0117\366\011\011\011\011\011$" # Uses: 662
"\000\002\000\000\000\000\000\000" # Uses: 649
"\334$&L" # Uses: 594
"\217\376\377\377" # Uses: 583
"\213\0151\331" # Uses: 567
"\376\377\377\377\377\377\377\377" # Uses: 562
"\023G\373\363" # Uses: 607
"\000\000\000\000\000\000\000\011" # Uses: 581
"A7A7 \366\377\377\377\377\377!!!!" # Uses: 526
"\001\000\000\003" # Uses: 507
"\377\000" # Uses: 466
"\241\002\000\000\000\000\000\000" # Uses: 421
"3\005" # Uses: 390
"\317W\353," # Uses: 435
"\000\000\000\000\000\000\000\025" # Uses: 399
"\010\000\000\000\000\000\000\000" # Uses: 337
"\262\215N(" # Uses: 268
"\370g\031\205" # Uses: 269
"-0" # Uses: 236
"\3572K\324" # Uses: 176
"\001\000\000\004" # Uses: 209
"\013 nteX: y" # Uses: 188
"\233\377\377\377" # Uses: 203
"t72en" # Uses: 186
"A-" # Uses: 200
"\225\006E\025" # Uses: 186
"g\351_i" # Uses: 174
"\377\377\377\377\377\377\003\000" # Uses: 166
"u$\264=" # Uses: 128
"-\317\235t" # Uses: 158
"\006\000" # Uses: 105
"\372$\241\316" # Uses: 79
"A 6" # Uses: 59
"HTTP1\337\315OK" # Uses: 44
"2\005" # Uses: 19
###### End of recommended dictionary. ######
Done 1806866 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.7CO8FAeebu corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.o07Gw3pMJ8 corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\001" # Uses: 40745
"\000\000\000\000\000\000\000\002" # Uses: 40557
"\002\000\000\000\000\000\000\000" # Uses: 40598
"\001\000\000\001" # Uses: 41165
"\020\000\000\000" # Uses: 41427
"\341\377\377\377" # Uses: 41091
"\005\000\000\000\000\000\000\000" # Uses: 40942
"\000*" # Uses: 40877
"c\000Homium.org" # Uses: 39139
"\211\000\000\000\000\000\000\000" # Uses: 40459
"chr\222mium.org" # Uses: 38471
"\000\000\000\375" # Uses: 40562
"chromi\016m.org" # Uses: 38434
"\012\000" # Uses: 39669
"\000\000\000g" # Uses: 40245
"\220hromium.org" # Uses: 38194
"1\000" # Uses: 40057
"\361\377\377\377" # Uses: 40176
"\014\000\000\000" # Uses: 39951
"\377\377\377\370" # Uses: 39988
"\000\000\000\000\000\000\000\360" # Uses: 39187
"\377\377\377\377\377\377\377\001" # Uses: 39270
"chr\000\000\0002m.org" # Uses: 37904
"\365\377\377\377" # Uses: 39582
"/\000\000\000" # Uses: 39486
"\001\000\000\000\000\000\000\003" # Uses: 39103
"\000\000\000\370" # Uses: 39948
"chromiu`.org" # Uses: 37275
"\023\000\000\000\000\000\000\000" # Uses: 39185
"\004\000\000\000\000\000\000\000" # Uses: 38922
"chrm\003org" # Uses: 38198
"chro2ium.org" # Uses: 37292
"\001\000\000\000\000\000\000\013" # Uses: 38787
"\001\000\000\000\000\000\000\363" # Uses: 38504
"\377\377\377\377\377\377\377\003" # Uses: 38206
"\000\000\000\260" # Uses: 38584
"\377\377\377\001" # Uses: 38639
"\377\377\377\377\377\377\377\020" # Uses: 38158
"\234\377\377\377" # Uses: 38497
"\376\377\377\377" # Uses: 38209
"\001\000\000\000\000\000\000X" # Uses: 38204
"\022\000\000\000\000\000\000\000" # Uses: 38084
"\371\377\377\377" # Uses: 38318
"\363\377\377\377" # Uses: 38382
"S\000\000\000\000\000\000\000" # Uses: 38185
"\007\000" # Uses: 38328
"\014\000\000\000\000\000\000\000" # Uses: 37656
"chrom\001\000\000" # Uses: 37875
"@\000\000\000\000\000\000\000" # Uses: 37802
"\000\000\000\000\000\000\000\010" # Uses: 37755
"\012\000\000\000\000\000\000\000" # Uses: 37589
"c/rom\001\000\000" # Uses: 37827
"chromium.trg" # Uses: 36026
"\011\000\000\000" # Uses: 37380
"\377\377\377\257" # Uses: 37391
"/\000" # Uses: 37465
")\000\000\000\000\000\000\000" # Uses: 36560
"\001H\001m\003org" # Uses: 36553
"chrohro\000" # Uses: 36042
"\377\377\377\377\377\377\377s" # Uses: 36567
"Y\000\000\000\000\000\000\000" # Uses: 35829
"\001\000\0002" # Uses: 35595
"\010\010\010\010.\000\000\000\000\000\000\000" # Uses: 34159
"\377\377\377\245" # Uses: 35270
"chromi\001\000" # Uses: 35200
"\000\000\000\000\000\000\000\006" # Uses: 34241
"crhm\003org" # Uses: 34538
"chrooium.o{g" # Uses: 32143
"\027\000\000\000\000\000\000\000" # Uses: 33343
"chromium.o{g" # Uses: 31860
"\000\000\000\000\000\000\000O.org" # Uses: 32015
"\001\000\000R" # Uses: 33010
"\346\377\377\377" # Uses: 28534
"\377\377\377\377\377\377\321\324" # Uses: 28093
"\001K" # Uses: 24455
"\377l" # Uses: 14762
"\357\377\377\377" # Uses: 13021
"\000\000\000\371" # Uses: 6715
###### End of recommended dictionary. ######
Done 48120627 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.o07Gw3pMJ8 corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.w6uj2HBAFj corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000\000\000\000\000\035" # Uses: 1544
"SVype" # Uses: 1550
"\000\000\000\000\000\000\0008" # Uses: 1571
"Conte" # Uses: 1530
"\013\000\000\000\000\000\000\000" # Uses: 1474
"VersU" # Uses: 1579
"\001\000\000," # Uses: 1538
"SequencetTy" # Uses: 1450
"V[12" # Uses: 1453
"\000\001\000\000" # Uses: 1511
"Vype" # Uses: 1441
"\377+" # Uses: 1506
"\006\000" # Uses: 1515
"\305\000\000\000" # Uses: 1448
"\001\000" # Uses: 1453
"\377\377\377\377\377\377\377T" # Uses: 1361
"\377\377\377\377\377\377\000\301" # Uses: 1344
"NotAfntTy" # Uses: 1244
"Vnte@ntTn" # Uses: 1277
"\000\000\000\000\201\000\000\000" # Uses: 1326
"92.416288067" # Uses: 1264
"Snte@nt" # Uses: 1289
"Na\357\277" # Uses: 1292
"\221\000\000\000\000\000\000\000" # Uses: 1201
"\377\377\377\377\377\377\377\033" # Uses: 1190
"NotAfte" # Uses: 1251
"\020\000\000\000\000\000\000\000" # Uses: 1220
"\377\032" # Uses: 1260
"smel." # Uses: 1245
"!\246\003\331" # Uses: 1220
"\000\000\001\000" # Uses: 1144
".\273\223\377" # Uses: 1276
"NotAfterequy" # Uses: 1103
"Ve?sion" # Uses: 1181
"\212\001\000\000\000\000\000\000" # Uses: 1200
"NotAftere" # Uses: 1124
"\366\377\377\377" # Uses: 1101
"Vn" # Uses: 1117
"Sesuence" # Uses: 1032
"\031\000\000\000\000\000\000\000" # Uses: 1040
"NotAftn" # Uses: 1064
"\000\000\000\004" # Uses: 1029
"Vypee" # Uses: 1037
"ype" # Uses: 1040
"\000\000" # Uses: 1063
"\000\000\000m" # Uses: 1072
"Vnty" # Uses: 973
"VersionType" # Uses: 883
"VntType" # Uses: 895
"\377\377\377\177" # Uses: 895
"pe" # Uses: 861
"NotAfte;requC" # Uses: 728
"\376\377\377\370" # Uses: 817
"Versi#o" # Uses: 762
"Versi" # Uses: 776
"Versio[" # Uses: 736
"NotAfterequ" # Uses: 683
"\001\000\000\000\000\000\000O" # Uses: 706
"\373\377\377\377" # Uses: 697
"\024\000\377\361" # Uses: 637
"\354\377\377\377" # Uses: 669
"Ve[rsio" # Uses: 581
"\314\377\377\377" # Uses: 543
"\005\000\000\000\000\000\000\000" # Uses: 518
"\367\377\377\377\377\377\377\177" # Uses: 502
"\001\000\000\000" # Uses: 522
"\017\000\000\000\000\000\000\000" # Uses: 476
"app" # Uses: 475
"\001&" # Uses: 407
"StentTy" # Uses: 341
"\017\000" # Uses: 314
"Vnt" # Uses: 199
"Versi#on" # Uses: 184
"er" # Uses: 178
"NotAfte;" # Uses: 181
"SVyp" # Uses: 119
"\001\000\000\000\000\000\000)" # Uses: 98
"\377\377\233G" # Uses: 51
###### End of recommended dictionary. ######
Done 4748429 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.w6uj2HBAFj corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.kqi4IwqVvQ corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#376290	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 47036 rss: 43Mb L: 99/1634 MS: 4 EraseBytes-ShuffleBytes-CMP-InsertByte- DE: "<\000\000\000\000\000\000\000"-
#377533	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 47191 rss: 43Mb L: 97/1634 MS: 3 ChangeASCIIInt-EraseBytes-InsertRepeatedBytes-
#420054	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 46672 rss: 43Mb L: 292/1634 MS: 1 EraseBytes-
#437708	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 48634 rss: 43Mb L: 96/1634 MS: 4 ChangeByte-ChangeBinInt-ChangeBinInt-EraseBytes-
#448965	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 49885 rss: 43Mb L: 1633/1633 MS: 2 CrossOver-EraseBytes-
#460512	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 51168 rss: 43Mb L: 96/1633 MS: 2 ShuffleBytes-EraseBytes-
#501939	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 50193 rss: 43Mb L: 96/1633 MS: 2 EraseBytes-InsertByte-
#524288	pulse  cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 47662 rss: 43Mb
#617512	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 47500 rss: 43Mb L: 96/1633 MS: 3 ChangeByte-InsertByte-EraseBytes-
#632454	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 48650 rss: 43Mb L: 193/1633 MS: 2 InsertByte-EraseBytes-
#676654	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 48332 rss: 43Mb L: 352/1633 MS: 5 ShuffleBytes-InsertRepeatedBytes-InsertByte-InsertRepeatedBytes-CrossOver-
#700807	REDUCE cov: 187 ft: 588 corp: 95/22Kb lim: 4096 exec/s: 46720 rss: 43Mb L: 320/1633 MS: 3 ShuffleBytes-InsertByte-EraseBytes-
#713596	REDUCE cov: 187 ft: 588 corp: 95/21Kb lim: 4096 exec/s: 47573 rss: 43Mb L: 160/1633 MS: 4 PersAutoDict-ChangeBit-ChangeBit-EraseBytes- DE: "\251\252\252\252\252\252\252\012"-
#802207	REDUCE cov: 187 ft: 588 corp: 95/21Kb lim: 4096 exec/s: 47188 rss: 43Mb L: 128/1633 MS: 1 EraseBytes-
#943172	REDUCE cov: 187 ft: 588 corp: 95/21Kb lim: 4096 exec/s: 47158 rss: 43Mb L: 256/1633 MS: 5 CopyPart-ShuffleBytes-EraseBytes-ShuffleBytes-InsertByte-
#958387	REDUCE cov: 187 ft: 588 corp: 95/21Kb lim: 4096 exec/s: 47919 rss: 43Mb L: 231/1633 MS: 5 EraseBytes-EraseBytes-ChangeBinInt-PersAutoDict-CrossOver- DE: "\000\001\000\000\000\000\000\000"-
#962926	REDUCE cov: 187 ft: 588 corp: 95/21Kb lim: 4096 exec/s: 48146 rss: 43Mb L: 224/1633 MS: 4 EraseBytes-ChangeByte-ChangeByte-CrossOver-
#971794	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 48589 rss: 43Mb L: 96/1633 MS: 3 ChangeBit-ShuffleBytes-CMP- DE: "\010\000"-
#1048576	pulse  cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 47662 rss: 43Mb
#1673202	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 47805 rss: 43Mb L: 96/1633 MS: 3 InsertRepeatedBytes-ChangeByte-EraseBytes-
#2097152	pulse  cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 47662 rss: 43Mb
#2472016	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 47538 rss: 43Mb L: 191/1633 MS: 4 InsertByte-CrossOver-EraseBytes-CMP- DE: "\001\000"-
#2476194	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 46720 rss: 43Mb L: 164/1633 MS: 3 CopyPart-ChangeBit-EraseBytes-
#2482454	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 46838 rss: 43Mb L: 163/1633 MS: 5 ChangeBinInt-ChangeASCIIInt-CrossOver-InsertByte-EraseBytes-
#2504015	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 47245 rss: 43Mb L: 162/1633 MS: 1 EraseBytes-
#2624081	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 46858 rss: 43Mb L: 385/1633 MS: 1 EraseBytes-
#2662678	REDUCE cov: 187 ft: 589 corp: 96/21Kb lim: 4096 exec/s: 46713 rss: 43Mb L: 161/1633 MS: 2 CMP-EraseBytes- DE: "\377\377\377\377\377\377\377\037"-
#3212934	NEW    cov: 187 ft: 591 corp: 97/23Kb lim: 4096 exec/s: 46564 rss: 43Mb L: 1248/1633 MS: 1 ChangeByte-
#3380964	REDUCE cov: 187 ft: 591 corp: 97/23Kb lim: 4096 exec/s: 46314 rss: 43Mb L: 237/1633 MS: 5 CrossOver-EraseBytes-CrossOver-ChangeASCIIInt-InsertRepeatedBytes-
#3404108	REDUCE cov: 187 ft: 591 corp: 97/23Kb lim: 4096 exec/s: 46631 rss: 43Mb L: 236/1633 MS: 4 ChangeByte-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#3426111	REDUCE cov: 187 ft: 591 corp: 97/23Kb lim: 4096 exec/s: 46298 rss: 43Mb L: 228/1633 MS: 3 CMP-CrossOver-EraseBytes- DE: "\367\377\377\377"-
#3441111	REDUCE cov: 187 ft: 591 corp: 97/22Kb lim: 4096 exec/s: 46501 rss: 43Mb L: 225/1633 MS: 5 InsertRepeatedBytes-ChangeBinInt-ChangeASCIIInt-EraseBytes-InsertRepeatedBytes-
#3510281	REDUCE cov: 187 ft: 591 corp: 97/22Kb lim: 4096 exec/s: 46803 rss: 43Mb L: 384/1633 MS: 5 ShuffleBytes-CMP-ShuffleBytes-EraseBytes-CMP- DE: "\377\377\377\377\377\377\377\007"-"\000\000\000\377"-
#4194304	pulse  cov: 187 ft: 591 corp: 97/22Kb lim: 4096 exec/s: 46091 rss: 43Mb
#5227650	REDUCE cov: 187 ft: 591 corp: 97/22Kb lim: 4096 exec/s: 45856 rss: 43Mb L: 353/1633 MS: 4 CrossOver-PersAutoDict-CopyPart-EraseBytes- DE: "\300\000\000\000\000\000\000\000"-
#5523705	DONE   cov: 187 ft: 591 corp: 97/22Kb lim: 4096 exec/s: 45650 rss: 43Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 13127
"\010\000\000\000\000\000\000\000" # Uses: 12834
"\000\000\000\000\000\000\000\017" # Uses: 12940
"*\003\000\000\000\000\000\000" # Uses: 12912
"\001\000\000\000\000\000\000\000" # Uses: 12862
"\007\377\377\377\377\377\377\377" # Uses: 13003
"\000\000" # Uses: 13207
"\000\000\000\000\000\000\000\037" # Uses: 12948
"\000\000\000\015" # Uses: 13137
"\300\000\000\000\000\000\000\000" # Uses: 12982
"\000\000\000\000" # Uses: 12844
"\017\000\000\000\000\000\000\000" # Uses: 13014
"\001\000" # Uses: 12903
"\000\000\000\000\000\000\000\000" # Uses: 12955
"2n\317\237q*\000\000" # Uses: 12896
"\007\000\000\000\000\000\000\000" # Uses: 12985
"\376\377\377\377\377\377\377\377" # Uses: 12871
"\000\001\000\000\000\000\000\000" # Uses: 12821
"\000\000\000\000\000\000\000\001" # Uses: 12788
"\013\000\000\000\000\000\000\000" # Uses: 12772
"\377\377\377\377\377\377\377\377" # Uses: 12972
"k\003\000\000\000\000\000\000" # Uses: 12922
"\377\377\377\377\377\377\000`" # Uses: 12944
"\377\377\377\377" # Uses: 13018
"\001\000\000\000" # Uses: 13145
"\007\000" # Uses: 13072
"Auth" # Uses: 12837
"\330\000\000\000\000\000\000\000" # Uses: 12829
"\006\000\000\000\000\000\000\000" # Uses: 12875
"\377\377\377\377\377\377\377+" # Uses: 12622
"\017\000\000\000" # Uses: 12741
"\251\252\252\252\252\252\252\012" # Uses: 12458
"\011\252\252\252\252\252\252\252" # Uses: 12152
"\377\377\377\377\377\377\377\000" # Uses: 12432
"\002\000\000\000\000\000\000\000" # Uses: 12427
"<\000\000\000\000\000\000\000" # Uses: 12063
"\010\000" # Uses: 10352
"\377\377\377\377\377\377\377\037" # Uses: 6384
"\367\377\377\377" # Uses: 4557
"\377\377\377\377\377\377\377\007" # Uses: 4454
"\000\000\000\377" # Uses: 4353
###### End of recommended dictionary. ######
Done 5523705 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.kqi4IwqVvQ corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.uQwImcnpes corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#4208177	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39328 rss: 43Mb L: 184/3452 MS: 2 ChangeBit-EraseBytes-
#4223778	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39474 rss: 43Mb L: 58/3452 MS: 1 EraseBytes-
#4230519	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39537 rss: 43Mb L: 181/3452 MS: 1 EraseBytes-
#4246880	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39322 rss: 43Mb L: 364/3452 MS: 1 EraseBytes-
#4275483	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39587 rss: 43Mb L: 14/3452 MS: 3 ChangeBinInt-EraseBytes-CopyPart-
#4331290	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39375 rss: 43Mb L: 34/3452 MS: 2 CopyPart-EraseBytes-
#4340231	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39456 rss: 43Mb L: 72/3452 MS: 1 EraseBytes-
#4348782	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39534 rss: 43Mb L: 73/3452 MS: 1 EraseBytes-
#4366270	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39335 rss: 43Mb L: 2846/3452 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#4370079	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39370 rss: 43Mb L: 344/3452 MS: 4 ChangeBinInt-ChangeASCIIInt-ShuffleBytes-EraseBytes-
#4398682	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39273 rss: 43Mb L: 71/3452 MS: 3 PersAutoDict-EraseBytes-CopyPart- DE: "\001\000\000\000\000\000\013\216"-
#4407468	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39352 rss: 43Mb L: 66/3452 MS: 1 EraseBytes-
#4450681	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39386 rss: 43Mb L: 332/3452 MS: 3 CMP-EraseBytes-CrossOver- DE: "\001\000\000\000\000\000\001\211"-
#4487603	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39364 rss: 43Mb L: 350/3452 MS: 2 CrossOver-EraseBytes-
#4500297	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39476 rss: 43Mb L: 283/3452 MS: 4 CopyPart-ChangeASCIIInt-ChangeByte-EraseBytes-
#4511003	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39570 rss: 43Mb L: 242/3452 MS: 1 EraseBytes-
#4514408	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39600 rss: 43Mb L: 36/3452 MS: 5 ShuffleBytes-ChangeASCIIInt-CopyPart-CopyPart-EraseBytes-
#4547805	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39546 rss: 43Mb L: 2711/3452 MS: 2 EraseBytes-CrossOver-
#4573903	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39430 rss: 43Mb L: 240/3452 MS: 3 EraseBytes-CopyPart-EraseBytes-
#4581536	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39496 rss: 43Mb L: 180/3452 MS: 3 PersAutoDict-InsertByte-EraseBytes- DE: "\377\377\377\377"-
#4595772	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39280 rss: 43Mb L: 57/3452 MS: 1 EraseBytes-
#4609226	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39395 rss: 43Mb L: 33/3452 MS: 4 PersAutoDict-ChangeBit-EraseBytes-CopyPart- DE: "\012\000"-
#4617341	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39464 rss: 43Mb L: 3088/3088 MS: 5 EraseBytes-ChangeBinInt-ChangeBit-ShuffleBytes-CopyPart-
#4617984	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39469 rss: 43Mb L: 239/3088 MS: 3 ChangeASCIIInt-InsertByte-EraseBytes-
#4628337	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39558 rss: 43Mb L: 80/3088 MS: 3 InsertByte-CrossOver-EraseBytes-
#4659053	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39483 rss: 43Mb L: 177/3088 MS: 1 EraseBytes-
#4685762	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39376 rss: 43Mb L: 48/3088 MS: 4 ShuffleBytes-CopyPart-EraseBytes-CrossOver-
#4692160	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39429 rss: 43Mb L: 78/3088 MS: 3 EraseBytes-ShuffleBytes-CopyPart-
#4704397	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39532 rss: 43Mb L: 40/3088 MS: 2 CrossOver-EraseBytes-
#4709706	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39577 rss: 43Mb L: 1060/3088 MS: 4 InsertByte-ChangeBinInt-InsertByte-EraseBytes-
#4748252	REDUCE cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39568 rss: 43Mb L: 347/3088 MS: 1 EraseBytes-
#4750467	DONE   cov: 435 ft: 693 corp: 131/20Kb lim: 4096 exec/s: 39260 rss: 43Mb
###### Recommended dictionary. ######
"\002\000\000\000\000\000\000\000" # Uses: 14639
"\035\000\000\000\000\000\000\000" # Uses: 14781
"\377\377\377\377\377\377\377\023" # Uses: 14622
"\000\000\000\000\000\000\000\000" # Uses: 14461
"\001\000\000\000\000\000\000\"" # Uses: 14486
"\377\377\377\177" # Uses: 15273
",\000\000\000\000\000\000\000" # Uses: 14469
"0.37.2097027.268435237.268435331" # Uses: 11444
"4398046510976.5.16256.0.0.2097047.2097151.4398046510976" # Uses: 10178
"\377\377\377\377" # Uses: 14744
"1\022" # Uses: 15041
"\177\000" # Uses: 14456
"\020\000\000\000" # Uses: 14009
"49.18.108.30.53" # Uses: 11188
"\001\000\000\000\000\000\001\331" # Uses: 12494
"\000\000\000\000\000\000\017\300" # Uses: 12130
"\001\000\000\000\000\000\000\000" # Uses: 11713
"\010\000\000\000\000\000\000\000" # Uses: 11304
"Y\000\000\000\000\000\000\000" # Uses: 9811
"\377\377\377\013" # Uses: 10279
"\017\000" # Uses: 10257
"\003\000\000\000\000\000\000\000" # Uses: 9524
"\012\000" # Uses: 9909
"\006\000\000\000" # Uses: 9002
"\344\377\377\377" # Uses: 9054
"2.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0." # Uses: 5807
"\377\377\377\377\377\377\377\001" # Uses: 7990
"\014\025536870785.343597382" # Uses: 6583
"n\002\000\000\000\000\000\000" # Uses: 7330
"\020\000\000 " # Uses: 7809
"\000\000\000\000\000\000\020b" # Uses: 7214
"\201\000\000\000" # Uses: 7254
"\000\000\000'" # Uses: 6525
"\001\000\000\000\000\000\013\216" # Uses: 5309
"\037\000\000\000\000\000\000\000" # Uses: 5303
"\000\000\000\200" # Uses: 4859
"s\000\000\000\000\000\000\000" # Uses: 4761
"\001\000\000\365" # Uses: 4222
"\377\377\377\377\377\377\012h" # Uses: 3558
"\001\030" # Uses: 3724
"\011\000" # Uses: 3035
"59.59.59.59.59.59.59.59.59.59.59.59.59.59.59.59.59.59.59.59.59.5" # Uses: 1801
"\006\000" # Uses: 2468
"\377\377\377\377\377\377\3774" # Uses: 1176
"\001\000\000\000\000\000\001\211" # Uses: 589
###### End of recommended dictionary. ######
Done 4750467 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.uQwImcnpes corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.6fCQ7Q3hB8 corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\004\000\000\000\000\000\000\000" # Uses: 30101
"\020\000\000\000\000\000\000\000" # Uses: 29969
"\022\000" # Uses: 30108
"@\000\000\032" # Uses: 30291
"\000\000\000\000\000\000\000\003" # Uses: 30180
"O\004\006" # Uses: 29848
"\022\000\000 " # Uses: 30053
"\237\000\000\005" # Uses: 30054
"\001\000\000\000\000\000\000\032" # Uses: 29509
"A\000\000\022" # Uses: 29396
"U\014\006" # Uses: 30010
"\001\000\000\000\000\000\000\005" # Uses: 29785
"ue" # Uses: 29880
"\377\377\377\377\377\377\377\001" # Uses: 29526
"\020\000\000 " # Uses: 29854
".ex" # Uses: 29947
"\177\001\000\000\000\000\000\000" # Uses: 29653
"c\002us0>\244=0:" # Uses: 29767
"c\002us0>\24440:" # Uses: 29856
"\000\000\000\000\000\000\000\000\000\000" # Uses: 29838
"Uus" # Uses: 29485
"\377\377" # Uses: 30041
"U\004\026" # Uses: 29814
"(\001\000\000\000\000\000\000" # Uses: 29728
"U\002\006" # Uses: 29591
"\000\000\000\002" # Uses: 29738
"A\000\000\036" # Uses: 29290
"U\375\006" # Uses: 29041
"\201\000\000\002" # Uses: 29223
"\000\000\000\000\000\000\000#" # Uses: 29049
"\001\000\000\032" # Uses: 29080
" \000\000\020" # Uses: 28627
"U=\006" # Uses: 28511
"\377\377\377\377\377\377\377*" # Uses: 28441
"\001\000\000\000" # Uses: 28347
"\001UUUUUUU" # Uses: 28148
"\245\373\010" # Uses: 28579
"(\004\010" # Uses: 27913
"U1" # Uses: 27285
"\000\000\000\022" # Uses: 26893
"\217\000\000\000\000\000\000\000" # Uses: 26983
"\001\000\000\016" # Uses: 26287
"\001\021" # Uses: 26472
"le.c`Omo" # Uses: 25135
"T\001\000\000\000\000\000\000" # Uses: 24449
"\002." # Uses: 24662
"\376\377\377\370" # Uses: 24647
"\021\000" # Uses: 24205
"?=" # Uses: 23788
"\027\000\000\000\000\000\000\000" # Uses: 23302
"us" # Uses: 23299
"U\010\006" # Uses: 23156
"U\016\006" # Uses: 23094
"U\004S" # Uses: 23090
"\005\000\000\240" # Uses: 22128
"\240\000\000\032" # Uses: 22117
"\357\274\256\342\204\200\357\274\204\357\277\245\354\274\242" # Uses: 21827
"\177\000\000\000" # Uses: 21793
"\001\000\000\200" # Uses: 21546
"\000\000\000\034" # Uses: 21529
"\000\000\000\000\000\000\000\021" # Uses: 19567
"\000\000\000\000\000\000\000k" # Uses: 18953
"\000\000\000\000\000\000\000\001" # Uses: 19094
"\001\000\000\000\000\000\000_" # Uses: 18199
"\377\377\377\377\377\377\377\371" # Uses: 16256
"2333333\003" # Uses: 15555
"\377\377\377\377\377\377\377\003" # Uses: 15530
"\000\000\000\000\000\000\000\023" # Uses: 14872
"le.CoOmo" # Uses: 13397
"\037\000\000\000\000\000\000\000" # Uses: 12450
"\375\320" # Uses: 8939
"U\004[" # Uses: 8603
"\001\016" # Uses: 8448
"\001\013" # Uses: 4219
"\031\000" # Uses: 3212
"\000\000\000\266" # Uses: 3004
"moun\0000\000u\004\010iew" # Uses: 2032
"\011\000\000\000\000\000\000\000" # Uses: 1368
###### End of recommended dictionary. ######
Done 40642874 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.6fCQ7Q3hB8 corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.QntP5qsinP corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#38461827	REDUCE cov: 727 ft: 1935 corp: 703/140Kb lim: 4580 exec/s: 337384 rss: 42Mb L: 261/2080 MS: 2 ShuffleBytes-EraseBytes-
#38539913	REDUCE cov: 727 ft: 1935 corp: 703/140Kb lim: 4580 exec/s: 338069 rss: 42Mb L: 54/2080 MS: 1 EraseBytes-
#38838162	REDUCE cov: 727 ft: 1935 corp: 703/140Kb lim: 4580 exec/s: 337723 rss: 42Mb L: 89/2080 MS: 4 EraseBytes-InsertByte-InsertByte-PersAutoDict- DE: "B\000\000\000\000\000\000\000"-
#38915583	REDUCE cov: 727 ft: 1935 corp: 703/140Kb lim: 4580 exec/s: 338396 rss: 42Mb L: 58/2080 MS: 1 EraseBytes-
#39983054	NEW    cov: 730 ft: 1939 corp: 704/140Kb lim: 4580 exec/s: 335992 rss: 42Mb L: 40/2080 MS: 1 ChangeByte-
#40018955	NEW    cov: 730 ft: 1940 corp: 705/140Kb lim: 4580 exec/s: 336293 rss: 42Mb L: 40/2080 MS: 1 PersAutoDict- DE: "\001\000\000\000\000\000\000\014"-
#40463615	DONE   cov: 730 ft: 1940 corp: 705/140Kb lim: 4580 exec/s: 334410 rss: 42Mb
###### Recommended dictionary. ######
"\021\000\000\000\000\000\000\000" # Uses: 78050
"\377@C\243" # Uses: 77750
"\022K\000N" # Uses: 77625
"m\000\000\000\000\000\000\000" # Uses: 77909
"\004\000\000\000\000\000\000\000" # Uses: 77424
"\003\000\000\000\000\000\000\000" # Uses: 76837
"\035\000\000\000\000\000\000\000" # Uses: 76589
"\326\326\326\326" # Uses: 76872
"\225\000\000\000\000\000\000\000" # Uses: 76888
"\001\000\000\000\000\000\000\001" # Uses: 76120
"QNCA" # Uses: 76688
"Y\000\000\000\000\000\000\000" # Uses: 76845
"\036\000\000\000\000\000\000\000" # Uses: 76335
"PNCA" # Uses: 76857
"\001\000\000\000\000\000\000\014" # Uses: 76565
":\000\000\000\000\000\000\000" # Uses: 76197
"\001\000\000\000\000\000\000\201" # Uses: 76857
"\001\000\000\000\000\000\000J" # Uses: 76297
"\034\001\000\000\000\000\000\000" # Uses: 76023
"\007\007\007\007" # Uses: 76356
"PNC:" # Uses: 76357
"JCNP" # Uses: 76386
"\020N\000K" # Uses: 76186
"\000\000\000\000\000\000\000\011" # Uses: 76091
"\000\000\000\000\000\000\000\\" # Uses: 76062
"\017N\000K" # Uses: 76504
"\377\377\377\377\377\377\377\001" # Uses: 76270
"\013\000\000\000\000\000\000\000" # Uses: 75630
"\376\377\377\377\377\377\377\377" # Uses: 75842
"BCNP" # Uses: 75404
"\000\000\000\000\000\000\000\000" # Uses: 73387
"e\000\000\000\000\000\000\000" # Uses: 70909
"\212\001\000\000\000\000\000\000" # Uses: 62117
"QNC\345" # Uses: 61294
"\000\000\000\000\000\000\000:" # Uses: 60577
"\210\207\377\225" # Uses: 61067
",\017\265\265" # Uses: 60782
"\314\000\000\000\000\000\000\000" # Uses: 56468
"\256\261\274\274" # Uses: 56904
"8\000\000\000\000\000\000\000" # Uses: 56005
"\257\000\000\000\000\000\000\000" # Uses: 55781
"\024\000\000\000\000\000\000\000" # Uses: 53577
"\377\377\264\265" # Uses: 52687
"\003\000" # Uses: 52658
"\000\002" # Uses: 50527
"\236\000\000\000\000\000\000\000" # Uses: 47919
"\001\000\000\000" # Uses: 43877
"~\001\000\000\000\000\000\000" # Uses: 42994
"\246\001\000\000\000\000\000\000" # Uses: 43004
"\213\000\000\000\000\000\000\000" # Uses: 37277
"B\000\000\000\000\000\000\000" # Uses: 33449
"\242\000\000\000\000\000\000\000" # Uses: 32130
"\377\377\377\377\377\377\377\312" # Uses: 31739
"\000\000\000\000\000\000\000\033" # Uses: 31550
"@\001\000\000\000\000\000\000" # Uses: 30765
"}\000\000\000\000\000\000\000" # Uses: 29786
"|\001\000\000\000\000\000\000" # Uses: 29034
"I\003\000\000\000\000\000\000" # Uses: 27017
"c\001\000\000\000\000\000\000" # Uses: 20892
":ACN" # Uses: 17030
"\005\000\000\000\000\000\000\000" # Uses: 14993
"\001\252\252\252\252\252\252\253" # Uses: 13975
"\377\377\377\377\377\377\377\377" # Uses: 10609
"ONCA" # Uses: 10849
"9\000\000\000\000\000\000\000" # Uses: 10092
"\200\000\000\000\000\000\000\000" # Uses: 9449
"\253\001\000\000\000\000\000\000" # Uses: 9288
"\001\000" # Uses: 8796
"\250\000\000\000\000\000\000\000" # Uses: 6111
"\302\004\000\000\000\000\000\000" # Uses: 3205
###### End of recommended dictionary. ######
Done 40463615 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.QntP5qsinP corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.p765YDLkK0 corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\021" # Uses: 3780
"\001\000\000\000\000\000\000\014" # Uses: 3770
"\017\000\000\000\000\000\000\000" # Uses: 3732
"?\000\000\000\000\000\000\000" # Uses: 3689
"\002\000\000\000\000\000\000\000" # Uses: 3578
"\001\000\000\000\000\000\000\001" # Uses: 3669
"l\000\000\000\000\000\000\000" # Uses: 3649
"\001\000\000\000\000\000\000\025" # Uses: 3537
"\000\000\000\000\000\000\000\014" # Uses: 3448
"\377\377\377\377\377\377\377B" # Uses: 3638
"\000\000\000\000\000\000\002\000" # Uses: 3614
"\377\377\377\377\377\377\377\004" # Uses: 3413
"\000\000\000\003" # Uses: 3492
"\011\000\000\000\000\000\000\000" # Uses: 3448
"\022\000\000\000\000\000\000\000" # Uses: 3465
"\377\377\377\377\377\377\377\010" # Uses: 3267
"\377\377\377\377\377\377\377\002" # Uses: 3395
"\024\000\000\000\000\000\000\000" # Uses: 3440
"A\000\000\000\000\000\000\000" # Uses: 3365
"\376\377\377\377\377\377\377\377" # Uses: 3288
"\377\377\377\377\377\377\377\017" # Uses: 3265
"\001\000\000\000\000\000\000\016" # Uses: 3237
"\000\000\000\000\000\000\000\321" # Uses: 3252
"\000\000\000\000\000\000\001\000" # Uses: 3313
"\002\377\377\377\377\377\377\377" # Uses: 3245
"\001\000\000\000\000\000\000\020" # Uses: 3304
"\001\000\000\000\000\000\001\000" # Uses: 3106
"\001\000\000\000\000\000\000\010" # Uses: 3131
"\001\000\000\000\000\000\000F" # Uses: 3159
"\000\000\000\000\000\000\000\015" # Uses: 2952
"\377\377\377\377\377\377\377Z" # Uses: 2979
"\214\000\000\000\000\000\000\000" # Uses: 3012
"\000\000\000\000\000\000\000\025" # Uses: 2929
"\274\003\000\000\000\000\000\000" # Uses: 2955
"\001\000\000\000\000\000\000<" # Uses: 2916
"\000\000\000\000\000\000\000\002" # Uses: 2943
"K\000\000\000\000\000\000\000" # Uses: 2856
"\001\000\000\000\000\000\001P" # Uses: 2836
"\001\000\000\000\000\000\000\004" # Uses: 2792
"\377\377\377\377\377\377\017\000" # Uses: 2792
"\030\000\000\000\000\000\000\000" # Uses: 2464
"\000\000\000\000\000\000\000\011" # Uses: 2383
"\031\000\000\000\000\000\000\000" # Uses: 2234
"\001\000\000\000\000\000\000u" # Uses: 2217
"\000\000\000\000\000\000\000\006" # Uses: 2072
"\001\000\000\000\000\000\000O" # Uses: 1959
"\002\000\000\000" # Uses: 1968
"\001\000\000\000\000\000\000\017" # Uses: 1949
"\254\000\000\000\000\000\000\000" # Uses: 1925
"\201\000\000\000\000\000\000\000" # Uses: 1847
"VUUUUUUU" # Uses: 1699
"\000\000\000\000\000\000\000\013" # Uses: 1601
"\000\000\000\000\000\000\000\024" # Uses: 1381
"\315\000\000\000\000\000\000\000" # Uses: 1352
"\000\000\000\000\000\000\0009" # Uses: 1458
"\004\000\000\000" # Uses: 1388
"\001\000\000\000\000\000\000\031" # Uses: 1349
"\001\000\000\000\000\000\000\220" # Uses: 1283
"\027\001\000\000\000\000\000\000" # Uses: 1307
"\000\020\000\000\000\000\000\000" # Uses: 1284
"\376\377\377\377\377\377\377\177" # Uses: 1279
"\377\377\377\377\377\377\377\030" # Uses: 1059
"\253\252\252\252\252\252\252*" # Uses: 1094
"\004\377\377\377\377\377\377\377" # Uses: 1034
"\000\000\000\000\000\000\000'" # Uses: 982
"\001\000\000\000\000\000\000\224" # Uses: 931
"\377\377\377\377\377\377\000d" # Uses: 879
"\001\000\000\000\000\000\000%" # Uses: 719
"\200\377\377\377\377\377\377\377" # Uses: 557
"\001\000\000\000\000\000\000\026" # Uses: 420
"\000\002\000\000\000\000\000\000" # Uses: 432
"\000\000\000\000\000\000\000\223" # Uses: 374
"\020\000\000\000\000\000\000\000" # Uses: 425
"\010\000\000\000\000\000\000\000" # Uses: 364
"O)\004\000\000\000\000\000" # Uses: 294
"\001\000\000\000\000\000\000\015" # Uses: 264
"2\000\000\000\000\000\000\000" # Uses: 239
"\000\000\000\000\000\000\000\017" # Uses: 165
###### End of recommended dictionary. ######
Done 7815528 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.p765YDLkK0 corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.xuiAp7QBo3 corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\001\264" # Uses: 3042
"\017\001\000\000" # Uses: 2935
"\333\014\000\000\000\000\000\000" # Uses: 2983
"U\007\003" # Uses: 2990
"\377\377\377\377\377\377\006\306" # Uses: 2923
"\377\377\006>" # Uses: 3043
"\377\377\377\377\377\377\377\026" # Uses: 2931
"\0033333333" # Uses: 2885
"]\003\000\000\000\000\000\000" # Uses: 2988
"\001\000\001\232" # Uses: 2817
"\002\000\000\240" # Uses: 2921
"\304\001" # Uses: 2759
"0!0\011\006\005+\016\003\002\032\005\000\004\024d\003}\0122\032\265\335&\213*a\346 \324\361f\256\200\260" # Uses: 2879
"\265\001" # Uses: 2823
"\000\000\000=" # Uses: 2741
"\001\014" # Uses: 2678
"\001\000\000\000\000\000\000D" # Uses: 2651
"\001\000\000\000\000\000\204<" # Uses: 2690
"~\010\000\000\000\000\000\000" # Uses: 2631
"\377\377\377\377\377\377\006\254" # Uses: 2544
"m\001\000\000\000\000\000\000" # Uses: 2585
"\000\000\000\006" # Uses: 2508
"4\\\262\213\035\214\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 2629
"\206\002\016^\022`8\227\033/\272e\035\206\215J:\015\355\272" # Uses: 2422
"@\235\017nf\022\002G\333\271\\\371\203b\2265\213\000!\362" # Uses: 2474
"test in\212\232\215\222\232\233\226\236te ca" # Uses: 2409
"\377\377\377\377\377\377\377\003" # Uses: 2387
"0!0\011\006\005+\016\003\002\032\005\000\004\024\036?\250\022\226\370\323h\\\234\340\250\263\0034\333R\210,\324" # Uses: 2384
"\004\000\000\000\000\000\000\000" # Uses: 2279
"\377\243" # Uses: 2270
"\312\001" # Uses: 2384
"\377\324" # Uses: 2247
"D\233\034[1\306\351\231\011fR>I\303\367s\300&\031\012" # Uses: 2191
"\201\000\000\000" # Uses: 2200
"\265\001\000\000\000\000\000\000" # Uses: 2207
"\001\000\000\000\000\000\006m" # Uses: 2123
"%\001\000\000\000\000\000\000" # Uses: 2131
"\377\377\377\377\377\377\377\036" # Uses: 2149
"\377\377\377\034" # Uses: 1981
"\377\377\377\377\377\377\377\023" # Uses: 2011
"\023\263\330\324m\002#\022P\227\255\227\320p\015\351\316\271\350\356" # Uses: 2026
"U\035$" # Uses: 1966
"\001\000\0019" # Uses: 1995
"\001\000\000\000\000\000\004s" # Uses: 1836
"\377\377\376\376" # Uses: 1888
"\225\001\000\000\000\000\000\000" # Uses: 1886
"\200\000\000\016" # Uses: 1871
"\000\000\000\000\000\000\000\235" # Uses: 1783
"2\\\262\213\035\214\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 1736
"\000\000\000\375" # Uses: 1688
"\001\000\000\000\000\000\000@" # Uses: 1650
"\177\000\000\000" # Uses: 1689
"0!0\011\006\005+\016\003\002\032\005\000\004\024\345\252\341\000\360\276X0ix[X$\277\037\245\251\217\2138" # Uses: 1569
"\001\000\002\254" # Uses: 1538
"\000\003" # Uses: 1471
"\001\000\000\000\000\000\000\035" # Uses: 1463
"\037\002\000\000\000\000\000\000" # Uses: 1281
"\316\001\000\000\000\000\000\000" # Uses: 1325
"U\004\002" # Uses: 1233
"\034\000\000\000" # Uses: 1177
"\031\000\000\000" # Uses: 1151
"\004\000\000\000" # Uses: 1076
"\377\177" # Uses: 1040
"\377\377\001\252" # Uses: 1012
"\013\000\000\000\000\000\000\000" # Uses: 960
"\376\377\377\377" # Uses: 904
"4\\\262\213\035\214\335l\277\370\0063\364e!\350z\215\363\221" # Uses: 805
"\340\335)\355\016\336\005\360]\305\327\353\262#M\035f\236\307\310" # Uses: 872
"t\000\000\000\000\000\000\000" # Uses: 814
"\026\000\000\000" # Uses: 803
"test intermediate(ca" # Uses: 731
"\376\377" # Uses: 697
"\002\271" # Uses: 616
"!\000\000\000\000\000\000\000" # Uses: 616
"\001\000\000\000\000\000\005\270" # Uses: 559
"\001\000\000\000\000\000\000\004" # Uses: 437
"\362\234\004\361-\303\355\252\021\002oS\310\014*\316\370\300\017O" # Uses: 392
"\015\000" # Uses: 365
###### End of recommended dictionary. ######
Done 8865323 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.xuiAp7QBo3 corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.8yhqHMaybt corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\000" # Uses: 19786
"\251\252\252\252\252\252\252\002" # Uses: 19884
"+\006\001\004\001\2027\025\007" # Uses: 19833
"\377\377\377\377\377\377\377\001" # Uses: 19859
"\016\000\000\000" # Uses: 20277
"*\206H\206\367\015\001\011" # Uses: 19834
"\377\377" # Uses: 20640
"\002\252\252\252\252\252\252\252" # Uses: 19970
"\020\000\000 " # Uses: 20410
"U\035\017" # Uses: 20417
"\253\006\001" # Uses: 20395
"\374\377\377\377" # Uses: 20191
"\377\377\377\026" # Uses: 20181
"\000\000\000\027" # Uses: 20361
"\000\000\000\000\036\011\313\213" # Uses: 19910
"\377\377\004Z" # Uses: 20216
"\001\000\000\000" # Uses: 20075
"W\035\016" # Uses: 20543
"\177\000\000\000\000\000\000\000" # Uses: 19472
"'\000\000\000\000\000\000\000" # Uses: 19592
"\010\000\000\000\000\000\000\000" # Uses: 19683
"\000\014" # Uses: 20370
"\377\377\377\377\377\377\377\003" # Uses: 19421
"\000\000\000\000\000\000\000\025" # Uses: 19513
"E\000\000\000\000\000\000\000" # Uses: 19455
"\377\377\377\014" # Uses: 19988
"U\035\023" # Uses: 19906
"\000\000" # Uses: 19879
"U\035\021" # Uses: 20036
"\005\000\000\000" # Uses: 19628
"\200\000" # Uses: 19930
"\006\000\000\000\000\000\000\000" # Uses: 19177
"\027\000\000\000" # Uses: 19401
"\001\001" # Uses: 19327
"U\025\021" # Uses: 18997
"U\035#" # Uses: 19072
"\000\000\000\000\000\000\000W" # Uses: 18292
"\213\001" # Uses: 18133
"\316\001" # Uses: 18061
"+\006\001\005\005\007\001\001" # Uses: 17334
"\325\371\376" # Uses: 17762
"\000\000\000\000" # Uses: 17440
"U\035\036" # Uses: 17722
"\177\000\000\007" # Uses: 16715
"\377\377\377\377\377\377\003\031" # Uses: 15873
"+\006\001\004\001\2027\025\012" # Uses: 15609
"\312\003\000\000\000\000\000\000" # Uses: 15101
"\004\000\000\000\000\000\000\000" # Uses: 14411
"+\006\001" # Uses: 14892
"\015\000\000\000" # Uses: 14450
"\377\377\377\377\377\377\377S" # Uses: 13694
"\002\000\000\000\000\000\000\000" # Uses: 13827
"\001\000\000\000\000\000\000\035" # Uses: 13610
"\004\000" # Uses: 13008
"\000\000\000\000\000\000\000T" # Uses: 12141
"Y\000\000\000\000\000\000\000" # Uses: 11802
"F\000\000\000\000\000\000\000" # Uses: 11588
"\001UUUUUUU" # Uses: 11149
"_\000\000\015" # Uses: 11181
"*\000\000\000\000\000\000\000" # Uses: 10038
"\266\002\000\000" # Uses: 9729
"\376\377\377\377\377\377\377\377" # Uses: 9007
"\377\377\377\002" # Uses: 8563
"1\000\000\000\000\000\000\000" # Uses: 7769
"\001\000\000\000\000\000\0008" # Uses: 7385
"\267\000\000\000\000\000\000\000" # Uses: 7195
"\001\000\000\000\000\000\000&" # Uses: 6590
"\001\002" # Uses: 6943
"\001\000\000\000\000\000\000\022" # Uses: 6467
"\177\000\000\035" # Uses: 6435
"\001\000\000\000\000\000\004\327" # Uses: 5367
"[\000\000\000\000\000\000\000" # Uses: 4919
"\003\000\000\200" # Uses: 4581
"\000\000\000\000\000\000\004y" # Uses: 3395
"\337\000\000\000\000\000\000\000" # Uses: 1804
"\200\000\000\013" # Uses: 1367
"q\000\000\000\000\000\000\000" # Uses: 805
"\000\000\004=" # Uses: 824
###### End of recommended dictionary. ######
Done 20809702 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.8yhqHMaybt corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.HfLlvUKQQp corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377" # Uses: 19459
"\317\375" # Uses: 19566
"\035\000" # Uses: 19478
"\001\000\000\000\000\000\000\011" # Uses: 19331
"\377\025" # Uses: 19520
"\321\375\000\000" # Uses: 19555
"\000\377" # Uses: 19587
"\003\000\000\000\000\000\000\000" # Uses: 19148
" \000\000\021" # Uses: 19339
"\377\177" # Uses: 19469
"\377\377\377\377\377\377\377l" # Uses: 19285
"<\000\000\000" # Uses: 19566
"\001\000\000\000\000\000\000\001" # Uses: 19181
"\376\377\377\377\377\377\377\377" # Uses: 18950
"\200\000" # Uses: 19428
"\001\200" # Uses: 19712
"\020\000\000 " # Uses: 19264
"\251\000\000\000\000\000\000\000" # Uses: 19448
"\377\377\377\377\377\377\377\377" # Uses: 19341
"\021\000\000 " # Uses: 19571
"\020\000\000\000" # Uses: 19354
"\377g" # Uses: 19377
"\000\000\375\320" # Uses: 19090
"\026\000\000\000\000\000\000\000" # Uses: 19234
"\324\000\000\000\000\000\000\000" # Uses: 19197
"\375\320" # Uses: 19149
"\000\000\000\200" # Uses: 19076
"\001\000\000\000\000\000\000\000" # Uses: 18763
"\376\377\377\377" # Uses: 18865
"\000\000\000\000\000\000\000\023" # Uses: 19252
"\011\000\000\000\000\000\000\000" # Uses: 19097
"\001\000\377\376" # Uses: 19153
"\001\000\000\021" # Uses: 19026
"\012\252\252\252\252\252\252\252" # Uses: 19022
"\377\377\377N" # Uses: 19017
"B\000\000\000" # Uses: 18962
"\200\000\000\000" # Uses: 19099
"\002\000\000\000\000\000\000\000" # Uses: 18883
"\377\377\377\377\377\377\000v" # Uses: 18641
"\001\000\000\000\000\000\001_" # Uses: 18589
"\012\000\000\000\000\000\000\000" # Uses: 18570
"y\001\000\000" # Uses: 18861
"\377\377\003\007" # Uses: 18817
"\037\000\000\020" # Uses: 18587
"\377\377\374\320" # Uses: 18323
"\316\000\000\000\000\000\000\000" # Uses: 18743
"\314\000" # Uses: 19028
"\000\010" # Uses: 18627
"\004\000\000\000\000\000\000\000" # Uses: 18261
"\000\000\000\000\000\000\000\004" # Uses: 18439
"\001\000\000W" # Uses: 18749
"\200\377\377\377\377\377\377\370" # Uses: 18410
"\005UUUUUUU" # Uses: 18546
"\377\377\377q" # Uses: 18462
"\001\000\000\000" # Uses: 18486
"\301\001\000\000\000\000\000\000" # Uses: 18408
"\375\377" # Uses: 18471
"\023\000\000\000" # Uses: 18027
"\201\000" # Uses: 18562
"\007fffffff" # Uses: 18005
"\025\000" # Uses: 18383
"\001\000nE" # Uses: 17992
"\377\377\377)" # Uses: 18040
"\370\377\377\377\377\377\377\177" # Uses: 17604
"\377\377\377\177" # Uses: 17384
"\001\000\000\000\000\000\000\025" # Uses: 17085
"\376\320" # Uses: 16875
"\000y" # Uses: 16638
"\377\377\377\376" # Uses: 16308
"\010\000\000\000" # Uses: 15972
"\317\375\000\000" # Uses: 15090
"\177\000\000\000" # Uses: 15010
"\000\000\000\000\000\000\0018" # Uses: 13729
"\201\000\000\000" # Uses: 12728
"\001\000\000\000\000\000\000\003" # Uses: 9443
"\005\000\000\000\000\000\000\000" # Uses: 8119
"\022\000\000 " # Uses: 7774
"\001M" # Uses: 5191
###### End of recommended dictionary. ######
Done 17253727 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.HfLlvUKQQp corpus/parse_name`
```

