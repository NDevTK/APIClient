# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: d7f0c36eddc39044a4a0558d9c86119a4204c400
run: https://github.com/NDevTK/APIClient/actions/runs/51198493612 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 23
```
  Downloaded once_cell v1.21.4
  Downloaded semver v1.0.28
  Downloaded unicode-ident v1.0.24
  Downloaded getrandom v0.4.2
  Downloaded serde_derive v1.0.228
  Downloaded proc-macro2 v1.0.106
  Downloaded serde_core v1.0.228
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded rayon-core v1.13.0
  Downloaded memchr v2.8.0
  Downloaded serde v1.0.228
  Downloaded clap_builder v4.6.0
  Downloaded indexmap v2.14.0
  Downloaded serde_json v1.0.150
  Downloaded rayon v1.12.0
  Downloaded winnow v1.0.3
  Downloaded hashbrown v0.17.1
  Downloaded syn v2.0.117
  Downloaded rustix v1.1.4
  Downloaded libc v0.2.186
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
   Compiling camino v1.2.2
   Compiling colorchoice v1.0.5
   Compiling anstyle-query v1.1.5
   Compiling rustix v1.1.4
   Compiling thiserror v2.0.18
   Compiling getrandom v0.4.2
   Compiling anstyle v1.0.14
   Compiling rayon-core v1.13.0
   Compiling serde_json v1.0.150
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling heck v0.5.0
   Compiling semver v1.0.28
   Compiling winnow v1.0.3
   Compiling cfg-if v1.0.4
   Compiling linux-raw-sys v0.12.1
   Compiling memchr v2.8.0
   Compiling clap_lex v1.1.0
   Compiling anyhow v1.0.102
   Compiling itoa v1.0.18
   Compiling current_platform v0.2.0
   Compiling bitflags v2.11.1
   Compiling strsim v0.11.1
   Compiling clap_builder v4.6.0
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling either v1.16.0
   Compiling once_cell v1.21.4
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling toml v1.1.2+spec-1.1.0
   Compiling tempfile v3.27.0
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 22.23s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.q5WIxe6JAg corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 223
```
"\002\000" # Uses: 182
"\377\021" # Uses: 184
"\001\000\000\000\000\000\000\002" # Uses: 155
"\377\377\001\320" # Uses: 181
"\000\000\000\000\000\000\014\014" # Uses: 173
"\000\007" # Uses: 160
"\364\000" # Uses: 174
"\001\020" # Uses: 190
"\001\000\000\000\000\000\000\005" # Uses: 173
"\000\000\000\000\000\000\000\006" # Uses: 158
"\377\377\377\377\377\377\377\021" # Uses: 149
"\014\000\000\000" # Uses: 152
"\377\377\000\001" # Uses: 158
"\000\000\000\000\000\000\000\027" # Uses: 139
"\000\000\000\000\000\000\000\007" # Uses: 182
"\021\000\000\000" # Uses: 129
")\000\000\000\000\000\000\000" # Uses: 137
"\001\002" # Uses: 155
"\000\000\000\000\000\000\002\224" # Uses: 134
"\013\000\000\000" # Uses: 118
"\330\000\000\000\000\000\000\000" # Uses: 150
"\377\007\000\000" # Uses: 135
"\000\000\000\006" # Uses: 118
"\000\000\002\204" # Uses: 128
"O\037\000\000\000\000\000\000" # Uses: 142
"\377\377\377\377\377\377\377\012" # Uses: 124
"\022\000\000\000" # Uses: 134
"\370\000\000\000\000\000\000\000" # Uses: 124
"\377\377\377\030" # Uses: 128
"\376\377\377\377\377\377\377\340" # Uses: 103
"\001\376" # Uses: 135
"\377\003" # Uses: 103
"\001\000\000\000\000\000\000\010" # Uses: 118
"\377\010" # Uses: 113
"\320\002\000\000" # Uses: 111
"\001\000\000\026" # Uses: 106
"\000\000\000\000\000\000\000\033" # Uses: 125
"\001\000\000\014" # Uses: 100
"\012\000\000\000\000\000\000\000" # Uses: 100
"\016\377\377\377\377\377\377\377" # Uses: 102
"\236\033" # Uses: 94
"\001\000" # Uses: 96
"\001\015\242\240" # Uses: 106
"!\000\000\000\000\000\000\000" # Uses: 92
" \000\000\000" # Uses: 90
"%\007\000\000" # Uses: 91
"\377\377\377\037" # Uses: 84
"\377M\021:" # Uses: 81
"\377\377" # Uses: 77
"\001\000\000\000\000\000\000\003" # Uses: 87
"\377\377\377\005" # Uses: 67
"\001\000\000\000\000\000\000\013" # Uses: 78
"\010\000\000\000\000\000\000\000" # Uses: 71
"\000@\000\000\000\000\000\000" # Uses: 60
"\267\001\000\000\000\000\000\000" # Uses: 69
"\374\377\003\000" # Uses: 63
"\377\377\377\021" # Uses: 63
"\001\017" # Uses: 57
"\037\377\377\377\377\377\377\377" # Uses: 55
"\212\000\000\000\000\000\000\000" # Uses: 57
"\000\000\000\032" # Uses: 52
"\022\003\000\000" # Uses: 50
"\011\000" # Uses: 61
"\001\010" # Uses: 36
"\036\377\377\377\377\377\377\377" # Uses: 42
"\356\000\000\000\000\000\000\000" # Uses: 34
"?\000\000\000\000\000\000\000" # Uses: 46
"\011\000\000\000" # Uses: 24
"\001\000\000\006" # Uses: 27
"\027\000\000\000\000\000\000\000" # Uses: 25
"\377\377\377\010" # Uses: 34
"\337\377\377\377\377\377\377\377" # Uses: 27
",\034\000\000" # Uses: 20
"\034\000\000\000\000\000\000\000" # Uses: 14
"\001\000\000\002" # Uses: 18
"Y\000\000\000" # Uses: 10
"LR\355\025\000\000\000\000" # Uses: 9
"\356\377\377\377" # Uses: 0
###### End of recommended dictionary. ######
Done 282127 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.q5WIxe6JAg corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.xtSKfeIFni corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\000\000\000\000" # Uses: 1805
"\001\000\000\000\000\000\001\024" # Uses: 1862
"0\015\006\011*\206H\206\367\273\001\001\013\005\000" # Uses: 1772
"\377\377\377\377\377\377\377\003" # Uses: 1808
"U\035\021" # Uses: 1705
"U\035\013" # Uses: 1788
"Q\035\037" # Uses: 1844
"\001\000\000\017" # Uses: 1727
"\013\000\000\000" # Uses: 1682
"\372\377\377\377" # Uses: 1674
"\001\027" # Uses: 1661
"\000\000\000\200" # Uses: 1704
"(\000\000\000" # Uses: 1567
"\000\016" # Uses: 1552
"\000\000\000\000\000\000\000\177" # Uses: 1620
"\377\023" # Uses: 1602
"\377\377\377\377\377\377\002\236" # Uses: 1623
"\026\000\000\000" # Uses: 1595
"\025\000\000\000\000\000\000\000" # Uses: 1548
"\001\000\000\004" # Uses: 1574
"\211\002\000\000" # Uses: 1532
"(\000" # Uses: 1551
"\001\000\000\021" # Uses: 1559
"\377\377\377\377\377\377\377\004" # Uses: 1428
"\373\377\377\377" # Uses: 1574
"\001\000\000\005" # Uses: 1523
"\000'" # Uses: 1491
"\213\002\000\000\000\000\000\000" # Uses: 1507
"+\000\000\000" # Uses: 1516
"\001\000\000\020" # Uses: 1470
"\000\000\000\031" # Uses: 1439
"0\015\006\011*\206H\206\367\015\001\001\015\005\000" # Uses: 1435
"W\035\037" # Uses: 1399
"\001\200" # Uses: 1390
"\376\377\377\372" # Uses: 1411
"\177\000\000\031" # Uses: 1400
"\377\377\377\377" # Uses: 1394
"\001\000\000\200" # Uses: 1233
"\000\000\000\000\000\000\003\270" # Uses: 1241
"\201\000" # Uses: 1321
"\377\377\377\377\377\377\006\345" # Uses: 1251
"\015\000" # Uses: 1263
"\003\000" # Uses: 1242
"\332\314\374\000" # Uses: 1177
"\000\000\000\000\000\000\000\006" # Uses: 1142
"\000\000\000\000\000\000\003\236" # Uses: 1117
"\001\000\000\012" # Uses: 1137
"\020\000\000\000\000\000\000\000" # Uses: 1065
"TUUUUUU\001" # Uses: 1023
"\201\000\000\017" # Uses: 1037
"\001\000\000\024" # Uses: 1094
"\016\000\000\000" # Uses: 1004
"0\015\006H\011*\206\206\367\015\001\001\013\005\000" # Uses: 1070
"\013\000\000\300" # Uses: 1015
"\012\000\000\300" # Uses: 992
"\201\000\000\002" # Uses: 934
"\377\377\377\377\377\377\377\017" # Uses: 936
"\230\003\000\000\000\000\000\000" # Uses: 963
"\001\000\000\000\000\000\000\005" # Uses: 953
"\000\000\000\000\000\000\000\200" # Uses: 844
"U\033\016" # Uses: 829
"\001\020" # Uses: 834
"\037\003\000\000\000\000\000\000" # Uses: 783
"\001\000\000\000" # Uses: 662
"\001*" # Uses: 696
"\027\000\000\000" # Uses: 645
"\000\000\000\000\000\000\002\022" # Uses: 653
"\371\377\377\377" # Uses: 564
"\177\000\000\003" # Uses: 611
"\377\377\377\025" # Uses: 535
"\377\177" # Uses: 543
"\003\000\000\000" # Uses: 498
"\000\000\000\027" # Uses: 490
"\376\377\377\377\377\377\377\007" # Uses: 403
"\377\377\377\377\377\377\377\000" # Uses: 219
"0\015\006\011*\006H\206\367\015\001\001\013\005\000" # Uses: 190
"\016\000" # Uses: 123
"\000\020" # Uses: 39
###### End of recommended dictionary. ######
Done 3367973 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.xtSKfeIFni corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.8mUpPfmNcV corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#53997013	REDUCE cov: 453 ft: 908 corp: 250/9800b lim: 4096 exec/s: 461512 rss: 42Mb L: 107/133 MS: 2 ChangeBinInt-EraseBytes-
#54210474	REDUCE cov: 453 ft: 908 corp: 250/9798b lim: 4096 exec/s: 459410 rss: 42Mb L: 98/133 MS: 1 EraseBytes-
#54218990	REDUCE cov: 453 ft: 908 corp: 250/9797b lim: 4096 exec/s: 459482 rss: 42Mb L: 106/133 MS: 1 EraseBytes-
#54316278	REDUCE cov: 453 ft: 908 corp: 250/9790b lim: 4096 exec/s: 460307 rss: 42Mb L: 99/133 MS: 3 ChangeBit-CMP-EraseBytes- DE: "*7"-
#54534859	REDUCE cov: 453 ft: 908 corp: 250/9788b lim: 4096 exec/s: 462159 rss: 42Mb L: 96/133 MS: 1 EraseBytes-
#54845439	REDUCE cov: 453 ft: 908 corp: 250/9787b lim: 4096 exec/s: 460886 rss: 42Mb L: 9/133 MS: 5 ChangeBit-ChangeBit-ChangeByte-ChangeBinInt-EraseBytes-
#54933371	REDUCE cov: 453 ft: 908 corp: 250/9784b lim: 4096 exec/s: 461624 rss: 42Mb L: 6/133 MS: 2 CopyPart-EraseBytes-
#55181728	REDUCE cov: 453 ft: 908 corp: 250/9783b lim: 4096 exec/s: 459847 rss: 42Mb L: 95/133 MS: 2 CMP-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#55383384	REDUCE cov: 453 ft: 909 corp: 251/9882b lim: 4096 exec/s: 461528 rss: 42Mb L: 99/133 MS: 1 CopyPart-
#55484954	DONE   cov: 453 ft: 909 corp: 251/9882b lim: 4096 exec/s: 458553 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000$" # Uses: 73656
"\001\032" # Uses: 77826
"\000\000\000\000\000\000\000\032" # Uses: 73550
"\377\377\377\377\377\377\377\377" # Uses: 73259
"\377\377\377\377" # Uses: 77186
"\001\000\000\002" # Uses: 77422
"\301\000\000\031" # Uses: 77531
"\0023333333" # Uses: 73353
"*\004" # Uses: 78176
"\377\377\377\377\377\377\377>" # Uses: 72986
"\377\377\377\377\377\377\377\026" # Uses: 73622
"\377\016" # Uses: 77659
"\000\002" # Uses: 77937
"\376\377\377\377\377\377\377\377" # Uses: 73056
"\377\377" # Uses: 77922
"\005\000\000\000" # Uses: 77020
"\035\000\000 " # Uses: 77379
"A\000\000\016" # Uses: 77907
"\377\377\377\377\377\377\377&" # Uses: 73329
"\017\000\000 " # Uses: 77242
"\001\002" # Uses: 78279
"\003\000\000\000\000\000\000\000" # Uses: 73306
"\005\000" # Uses: 78064
"\001\000\000\000\000\000\000\001" # Uses: 72729
"\200\000\000\001" # Uses: 76784
"\000\000\000\000\000\000\000\000" # Uses: 73215
"\001\000\000\000\000\000\000-" # Uses: 73311
"\000\000\000\000\000\000\000H" # Uses: 73240
"\000\000\000\000\000\000\000\012" # Uses: 73448
"*_" # Uses: 77661
"*7" # Uses: 77928
"\201\000\000\002" # Uses: 76952
"\003\000\000 " # Uses: 77388
"j\004" # Uses: 77959
"\001\006" # Uses: 78003
"*\003" # Uses: 77995
"\001\000\000\000" # Uses: 77332
"#\000\000\000\000\000\000\000" # Uses: 72755
"7\200\203\000" # Uses: 77282
"\377\377\377\001" # Uses: 77203
"\002\004" # Uses: 78145
"*;" # Uses: 78128
"*@" # Uses: 77177
"*$" # Uses: 77799
"(\003" # Uses: 77527
"\000\000" # Uses: 77322
"\013\000\000 " # Uses: 77205
"\013\000" # Uses: 77672
"\301\000\000A" # Uses: 77024
"2\004" # Uses: 77526
",\000\000\000\000\000\000\000" # Uses: 73266
"\037\000\000\020" # Uses: 76758
"\000\023" # Uses: 77858
":\004" # Uses: 76964
"\004\000" # Uses: 75619
"*\0030'0%\006\010+\006\001\005\005\007\002\001\026\031https://example.com/1_2_" # Uses: 59894
"\014\000\000\000\000\000\000\000" # Uses: 68967
"\377\377\377\377\377\377\377(" # Uses: 66785
"\000\006" # Uses: 64281
"U\035" # Uses: 61915
"\011\006" # Uses: 60573
"u\035" # Uses: 53582
"\001\000\000\000\000\000\000\003" # Uses: 49031
"\232\003" # Uses: 52163
"*\023" # Uses: 10765
"\377\377\377\377\377\377\377\001" # Uses: 5436
"U\025" # Uses: 2067
###### End of recommended dictionary. ######
Done 55484954 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.8mUpPfmNcV corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.RdT9buZchC corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\007" # Uses: 5244
"\377\377\377\377\377\377\377\320" # Uses: 5318
"U\035\021" # Uses: 5397
"5\001\000\000\000\000\000\000" # Uses: 5294
"1\0350\033\006\003U\004\003\014\024test inter?ediate ca" # Uses: 5326
"U\035$" # Uses: 5394
"\376\377\377\326" # Uses: 5302
"\000\000\000\377" # Uses: 5410
"\000\271" # Uses: 5211
"\000\000\000\000\000\000\001\200" # Uses: 5183
"\001UUUUUUU" # Uses: 5235
"\377\377\377\377\377\377\000\200" # Uses: 5425
"\377\377\377\377\377\377\0002" # Uses: 5299
"\024\000\000\000\000\000\000\000" # Uses: 5304
"\001\000\000\000\000\000\000\030" # Uses: 5219
"\222\000\000\000\000\000\000\000" # Uses: 5246
"\377\377" # Uses: 5194
"\001\200" # Uses: 5237
"U\035\037" # Uses: 5366
"\000\000\000\000\000\000\000\017" # Uses: 5116
"\037\000\000\200" # Uses: 5243
"\177\000\000\000" # Uses: 5162
"\377\177" # Uses: 5042
"0\000\000\300" # Uses: 5209
"c\000\000\000\000\000\000\000" # Uses: 5269
"\003\000\000\000" # Uses: 5056
"\001\000\000\000\000\000\000\330" # Uses: 5188
"\377\377\377\377\377\377\310k" # Uses: 5083
" \000\000\020" # Uses: 5251
"\377\377\377\377\377\377\377\201" # Uses: 5164
"\003\000" # Uses: 5070
"\000\000\000\000\000\000\000\001" # Uses: 5002
"U\035%" # Uses: 5114
"\011\000\000\000\000\000\000\000" # Uses: 4933
"\000\000\000\000\000\000\002\210" # Uses: 4984
"\200\000" # Uses: 5049
"\001\000" # Uses: 4834
"\035\000\000\000\000\000\000\000" # Uses: 4898
"\001\000\000\000\000\000\000\001" # Uses: 4769
"\025\000\000\000\000\000\000\000" # Uses: 4864
"\006\000\000\000\000\000\000\000" # Uses: 4791
"U\035\034" # Uses: 4840
"=\000\000\000\000\000\000\000" # Uses: 4852
"\000\000\000\360" # Uses: 4653
"\377\377\377\377\377\377\377\034" # Uses: 4756
"1\0350\033\006\003U\004\003=\024Test Intermediate CA" # Uses: 4705
"\000\000\000\000\000\000\000%" # Uses: 4697
"\377\377\377\013" # Uses: 4707
"U\035\033" # Uses: 4667
"\001\000\000\000\000\000\000\227" # Uses: 4564
"\001\000\000\000\000\000\000," # Uses: 4624
"\033\262\007\000\000\000\000\000" # Uses: 4550
"\004\000\000\000" # Uses: 4482
"\005\000\000\000" # Uses: 4467
"\212\000" # Uses: 4261
"\000\015" # Uses: 4326
"\377\377\377\377\377\377\000l" # Uses: 4201
"\007\000" # Uses: 4202
"\001\346" # Uses: 4236
"1\0350\033\006\003U\004\364\014\024test intermediate ca" # Uses: 4152
"\001\000\000\200" # Uses: 4140
"\006\000\000\000" # Uses: 4067
"\016\000\000\000\000\000\000\000" # Uses: 3905
"\001\000\000\003" # Uses: 3656
"1\0350\033\006\003U\004\003\014\024test intermetiate ca" # Uses: 3462
"\004\000" # Uses: 3345
"\377\377\377\375" # Uses: 3316
"\377\377\377\377\377\377\000\253" # Uses: 3186
"\376\377\377\364" # Uses: 3002
"\000\000\000\327" # Uses: 3017
"\000\000\000\003" # Uses: 2849
"\333\001\000\000\000\000\000\000" # Uses: 2722
"\377\377\377\377\377\377\377\203" # Uses: 2719
"\000\000\000\000\000\000\000\351" # Uses: 2331
"1\0350\033\006\003U\004\003\014\024test\001uuuuuuudiate ca" # Uses: 2323
"\007\000\000\000\000\000\000\000" # Uses: 877
"\016\000" # Uses: 498
"\375\320" # Uses: 231
###### End of recommended dictionary. ######
Done 9646881 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.RdT9buZchC corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.BY8LCA1V3b corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"j\000" # Uses: 8081
"ConteTntype" # Uses: 7923
"\351\377\377\377" # Uses: 7775
"DeltaFro" # Uses: 7743
"\377\377\377\361" # Uses: 7767
"\023\000\000\000\000\000\000\000" # Uses: 7529
"M\000\000\000\000\000\000\000" # Uses: 7763
"\014\000\000\000\000\000\000\000" # Uses: 7495
"\377\377\014\005" # Uses: 7506
"\377\377\377\377\377\377\377O" # Uses: 7288
"RRRRRRRRRRRRRRR" # Uses: 7165
"\377\023" # Uses: 7178
"_\001\000\000\000\000\000\000" # Uses: 7283
"o\000\000\000\000\000\000\000" # Uses: 7152
"\011\000\000\000" # Uses: 7023
"c\000\000\000\000\000\000\000" # Uses: 7137
"\003\000\000\000\000\000\000\000" # Uses: 7033
"\377\377\377\015" # Uses: 6879
"NumParen" # Uses: 6558
"\377\377\377\367" # Uses: 6618
"h\000\000\000\000\000\000\000" # Uses: 6524
"\000\006" # Uses: 6468
"\000\000\000\000\000\000\000\005" # Uses: 6316
"Versi]n" # Uses: 6384
"\017\000\000\000" # Uses: 6326
"BlockedSP" # Uses: 6216
"\002\000\000\000" # Uses: 6296
"\377\377\377\377\377\377\377\005" # Uses: 6106
",\000\000\000\000\000\000\000" # Uses: 5987
"\377\377\377\377\377\377\377\012" # Uses: 6113
"ContentTyp" # Uses: 6009
"\377\377\377\011" # Uses: 5800
"Conte" # Uses: 5767
"\000\000\000\317" # Uses: 5571
"\004\000\000\000\000\000\000\000" # Uses: 5468
"\001\012" # Uses: 5563
"NumPType" # Uses: 5355
"\001\026" # Uses: 5300
"\000\000\000\000\000\000\000+" # Uses: 5170
"\001\014" # Uses: 5195
"\377\377\377\377\377\377\377L" # Uses: 5239
"\265\000\000\000\000\000\000\000" # Uses: 5248
"\011\000\000\000\000\000\000\000" # Uses: 5179
"\001\000\000\000\000\000\001r" # Uses: 5089
"\014C\352\213\315\351\374;\312\026Vd\254\202\025V~4\211\3259:\014\201\341\247\221A\231.\031S" # Uses: 4942
"NumP" # Uses: 3771
"SequenAe" # Uses: 3504
"\377\004" # Uses: 3340
"mNPu are" # Uses: 3303
"~\000\000\000\000\000\000\000" # Uses: 3117
"\001\000\000\000\000\000\000\323" # Uses: 2898
"MS\000\000\000\000\000\000" # Uses: 2769
"\263\030.(\232\343M\337+\346C\253y\302D0\026\005\372\017\036\252\346\321\017\271)`\012\370M\360" # Uses: 2726
"ContentTipe" # Uses: 2671
"\010\000\000\000\000\000\000\000" # Uses: 2789
"\377\377\377\004" # Uses: 2644
"\261?\242\346\023\032\210\212\001\363\326 V\373\016\373\351\231\353kn\024\222v\023\340+\250\270\373\004n" # Uses: 2564
"\001\000\000\000\000\000\000n" # Uses: 2618
"\377\377\377\377\377\377\377F" # Uses: 2602
" Seque" # Uses: 2602
"\357\200\030&\314)\000\000" # Uses: 2494
"\377\377\377\002" # Uses: 2309
"\001\000" # Uses: 2130
"ContenpType" # Uses: 1748
"\376\377\377\351" # Uses: 1702
"\362\377\377\377" # Uses: 1744
"\000\000\000\237" # Uses: 1697
"\000\000\000\000\000\000\000i" # Uses: 1592
"\377\377\377\377\377\377\377\001" # Uses: 1568
"\000\000\000\367" # Uses: 1534
"Seq" # Uses: 1535
"NumParent" # Uses: 1526
"\377\034" # Uses: 1372
"\377\377\377\377\377\377\377\003" # Uses: 1314
"\001\000\000\000\000\000\000\006" # Uses: 929
"\000\000\000\376" # Uses: 926
"\013\314\314\313" # Uses: 432
";\003\000\000\000\000\000\000" # Uses: 233
###### End of recommended dictionary. ######
Done 15343530 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.BY8LCA1V3b corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.Y3GHJYAhom corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\016\000\000\000\000\000\000\000" # Uses: 4404
"\377\006" # Uses: 4382
"\320\375" # Uses: 4470
"\377\377\377\377\377\377\377\003" # Uses: 4385
"\377\377\377\377\377\377\3775" # Uses: 4460
"3\030" # Uses: 4342
"\300\000\000\036" # Uses: 4484
"b\000\000\000\000\000\000\000" # Uses: 4260
"\001\000\000\000\000\000\0001" # Uses: 4281
"y\000\000\000\000\000\000\000" # Uses: 4180
"@\000\000\000\000\000\000\000" # Uses: 4228
"\000\000\000\000\000\000\0009" # Uses: 4158
"\000\000\000\000\000\000\000 " # Uses: 4233
"G\000\000\000\000\000\000\000" # Uses: 4146
"\375\320" # Uses: 4265
"\177\000" # Uses: 4104
"\007\000\000\000\000\000\000\000" # Uses: 4110
"\001\021" # Uses: 4077
":\000\000\000\000\000\000\000" # Uses: 3992
"\000\000\000\200" # Uses: 3983
"\377\377" # Uses: 4005
"\377\377\377\010" # Uses: 3979
"\000\000\000\007\377\377\377\377" # Uses: 3942
"\000\000\001\002" # Uses: 4061
"86\000\000" # Uses: 4024
"@\000\000\033" # Uses: 3891
"\000\232" # Uses: 3898
"\001\000\000\000\000\000\000\000" # Uses: 3861
"\027\000" # Uses: 3879
"24" # Uses: 3772
"\020\000" # Uses: 3959
"\000\000\000\000\000\000\0001" # Uses: 3647
"z\000\000\000\000\000\000\000" # Uses: 3602
"\276\377\377\317" # Uses: 3716
"A\000\000\036" # Uses: 3534
"\000\377" # Uses: 3613
"\000\200\000\000" # Uses: 3503
"\377\377\377\377\377\377\377(" # Uses: 3347
"\001\000\000\000\000\000\000\016" # Uses: 3179
"\377\377\377\377\377\377\377_" # Uses: 3051
"\012\000\000\000" # Uses: 3129
"\004\000\000\000\000\000\000\000" # Uses: 2925
"+\000\000\000\000\000\000\000" # Uses: 2909
"\001\005" # Uses: 2732
" \000\000\000" # Uses: 2704
"\000\000\000\000\000\000\000\014" # Uses: 2172
"?\000\000\032" # Uses: 1997
"\001\000\000\000\000\000\000\001" # Uses: 1910
"\003\002\000\000" # Uses: 1678
"\376\377" # Uses: 1668
"\013\000\000\000\000\000\000\000" # Uses: 1503
"\000\00089" # Uses: 1462
"1\000\000\000\000\000\000\000" # Uses: 1513
"\000\0000Z" # Uses: 1418
"\377\377\377\027" # Uses: 1427
"*\000\000\000\000\000\000\000" # Uses: 1480
"\377\377\377\377" # Uses: 1234
"\200\000" # Uses: 1262
"\000\000\000\000\000\000\000\012" # Uses: 1235
"\377\377\000\000" # Uses: 1087
"\001\000\000\000\000\000\000\003" # Uses: 1044
"\000\000\002\002" # Uses: 993
"1141" # Uses: 934
"\377\000\000\000" # Uses: 942
"8\000\000\000\000\000\000\000" # Uses: 939
"\001\001\000\000" # Uses: 804
"\000\00060" # Uses: 625
"\016\000" # Uses: 631
"\377\377\377\377\377\377\377\002" # Uses: 524
"\034\000\000\000\000\000\000\000" # Uses: 312
"\377\377Z*" # Uses: 251
"\030\002" # Uses: 91
"\014\000\000\000\000\000\000\000" # Uses: 118
"<\012\000\000" # Uses: 70
"\000\000\000\000\000\000\000\004" # Uses: 73
"\377\377\377\177" # Uses: 66
"\256)\017\000\000\000\000\000" # Uses: 60
"5\000" # Uses: 43
###### End of recommended dictionary. ######
Done 4994502 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.Y3GHJYAhom corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.kvyw9yCXhU corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 80
```
#1718324	REDUCE cov: 2101 ft: 13143 corp: 2976/334Kb lim: 540 exec/s: 22029 rss: 42Mb L: 21/531 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#1718430	REDUCE cov: 2101 ft: 13143 corp: 2976/334Kb lim: 540 exec/s: 22031 rss: 42Mb L: 15/531 MS: 1 EraseBytes-
#1718456	REDUCE cov: 2101 ft: 13144 corp: 2977/334Kb lim: 540 exec/s: 22031 rss: 42Mb L: 135/531 MS: 1 ChangeByte-
#1718682	REDUCE cov: 2101 ft: 13145 corp: 2978/334Kb lim: 540 exec/s: 22034 rss: 42Mb L: 78/531 MS: 1 CopyPart-
#1718888	REDUCE cov: 2101 ft: 13145 corp: 2978/334Kb lim: 540 exec/s: 22037 rss: 42Mb L: 29/531 MS: 1 EraseBytes-
#1718936	REDUCE cov: 2101 ft: 13145 corp: 2978/334Kb lim: 540 exec/s: 22037 rss: 42Mb L: 66/531 MS: 3 ChangeASCIIInt-PersAutoDict-EraseBytes- DE: "\000\000\000\001"-
#1719052	REDUCE cov: 2101 ft: 13145 corp: 2978/334Kb lim: 540 exec/s: 22039 rss: 42Mb L: 433/531 MS: 1 EraseBytes-
#1719223	NEW    cov: 2101 ft: 13149 corp: 2979/335Kb lim: 540 exec/s: 22041 rss: 42Mb L: 459/531 MS: 1 CopyPart-
#1719380	NEW    cov: 2101 ft: 13152 corp: 2980/335Kb lim: 540 exec/s: 22043 rss: 42Mb L: 153/531 MS: 2 PersAutoDict-ChangeBit- DE: "\001n"-
#1719501	REDUCE cov: 2101 ft: 13152 corp: 2980/335Kb lim: 540 exec/s: 22044 rss: 42Mb L: 46/531 MS: 1 EraseBytes-
#1719671	REDUCE cov: 2101 ft: 13161 corp: 2981/335Kb lim: 540 exec/s: 22047 rss: 42Mb L: 484/531 MS: 5 InsertRepeatedBytes-ChangeByte-CMP-ChangeASCIIInt-CopyPart- DE: "011.43.11"-
#1719684	REDUCE cov: 2101 ft: 13161 corp: 2981/335Kb lim: 540 exec/s: 22047 rss: 42Mb L: 158/531 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#1719936	NEW    cov: 2101 ft: 13162 corp: 2982/336Kb lim: 540 exec/s: 22050 rss: 42Mb L: 538/538 MS: 2 InsertByte-CopyPart-
#1720300	REDUCE cov: 2101 ft: 13162 corp: 2982/336Kb lim: 540 exec/s: 22055 rss: 42Mb L: 14/538 MS: 4 ShuffleBytes-CopyPart-EraseBytes-EraseBytes-
#1720362	REDUCE cov: 2101 ft: 13162 corp: 2982/336Kb lim: 540 exec/s: 22055 rss: 42Mb L: 11/538 MS: 2 ShuffleBytes-EraseBytes-
#1720419	REDUCE cov: 2101 ft: 13164 corp: 2983/336Kb lim: 540 exec/s: 22056 rss: 42Mb L: 372/538 MS: 2 PersAutoDict-InsertRepeatedBytes- DE: "\013\000\000\000\000\000\000\000"-
#1720422	REDUCE cov: 2101 ft: 13164 corp: 2983/336Kb lim: 540 exec/s: 22056 rss: 42Mb L: 26/538 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#1720466	REDUCE cov: 2101 ft: 13164 corp: 2983/336Kb lim: 540 exec/s: 22057 rss: 42Mb L: 180/538 MS: 4 CopyPart-ChangeBinInt-CopyPart-EraseBytes-
#1720512	REDUCE cov: 2101 ft: 13164 corp: 2983/336Kb lim: 540 exec/s: 22057 rss: 42Mb L: 6/538 MS: 1 EraseBytes-
#1720580	REDUCE cov: 2101 ft: 13165 corp: 2984/336Kb lim: 540 exec/s: 22058 rss: 42Mb L: 293/538 MS: 3 PersAutoDict-CopyPart-CopyPart- DE: "\000A"-
#1721008	REDUCE cov: 2101 ft: 13166 corp: 2985/337Kb lim: 540 exec/s: 22064 rss: 42Mb L: 256/538 MS: 3 PersAutoDict-PersAutoDict-CopyPart- DE: "\000\026"-"\000\000\000\000\000\000\000\007"-
#1721351	REDUCE cov: 2101 ft: 13166 corp: 2985/337Kb lim: 540 exec/s: 22068 rss: 42Mb L: 49/538 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#1721433	NEW    cov: 2101 ft: 13167 corp: 2986/337Kb lim: 540 exec/s: 22069 rss: 42Mb L: 193/538 MS: 2 ChangeASCIIInt-CrossOver-
#1721474	REDUCE cov: 2101 ft: 13167 corp: 2986/337Kb lim: 540 exec/s: 22070 rss: 42Mb L: 107/538 MS: 1 EraseBytes-
#1721621	REDUCE cov: 2101 ft: 13167 corp: 2986/337Kb lim: 540 exec/s: 22072 rss: 42Mb L: 14/538 MS: 2 InsertRepeatedBytes-EraseBytes-
#1722007	REDUCE cov: 2101 ft: 13167 corp: 2986/337Kb lim: 540 exec/s: 22077 rss: 42Mb L: 6/538 MS: 1 EraseBytes-
#1722238	REDUCE cov: 2101 ft: 13167 corp: 2986/337Kb lim: 540 exec/s: 22079 rss: 42Mb L: 320/538 MS: 1 EraseBytes-
#1722319	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22081 rss: 42Mb L: 266/538 MS: 1 CopyPart-
#1722396	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22082 rss: 42Mb L: 60/538 MS: 2 ChangeASCIIInt-EraseBytes-
#1722462	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22082 rss: 42Mb L: 44/538 MS: 1 EraseBytes-
#1722678	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22085 rss: 42Mb L: 170/538 MS: 1 CrossOver-
#1722690	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22085 rss: 42Mb L: 138/538 MS: 2 ChangeASCIIInt-EraseBytes-
#1722846	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22087 rss: 42Mb L: 64/538 MS: 1 EraseBytes-
#1723035	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22090 rss: 42Mb L: 251/538 MS: 4 ChangeBit-PersAutoDict-InsertRepeatedBytes-EraseBytes- DE: "1271,mc"-
#1723107	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22091 rss: 42Mb L: 37/538 MS: 2 ChangeBit-EraseBytes-
#1723229	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22092 rss: 42Mb L: 13/538 MS: 2 ShuffleBytes-EraseBytes-
#1723806	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22100 rss: 42Mb L: 141/538 MS: 2 ShuffleBytes-EraseBytes-
#1723872	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22100 rss: 42Mb L: 12/538 MS: 1 EraseBytes-
#1723938	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22101 rss: 42Mb L: 230/538 MS: 1 EraseBytes-
#1724019	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22102 rss: 42Mb L: 60/538 MS: 1 EraseBytes-
#1724055	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22103 rss: 42Mb L: 202/538 MS: 1 EraseBytes-
#1724246	REDUCE cov: 2101 ft: 13169 corp: 2987/337Kb lim: 540 exec/s: 22105 rss: 42Mb L: 169/538 MS: 1 EraseBytes-
#1724302	REDUCE cov: 2101 ft: 13170 corp: 2988/337Kb lim: 540 exec/s: 22106 rss: 42Mb L: 204/538 MS: 1 EraseBytes-
#1724548	REDUCE cov: 2101 ft: 13170 corp: 2988/337Kb lim: 540 exec/s: 22109 rss: 42Mb L: 5/538 MS: 1 EraseBytes-
#1724793	NEW    cov: 2101 ft: 13171 corp: 2989/337Kb lim: 540 exec/s: 22112 rss: 42Mb L: 362/538 MS: 5 ChangeASCIIInt-CrossOver-PersAutoDict-CopyPart-ChangeByte- DE: "\217\005"-
#1724814	REDUCE cov: 2101 ft: 13171 corp: 2989/337Kb lim: 540 exec/s: 22113 rss: 42Mb L: 9/538 MS: 1 EraseBytes-
#1724916	REDUCE cov: 2101 ft: 13171 corp: 2989/337Kb lim: 540 exec/s: 22114 rss: 42Mb L: 203/538 MS: 2 ChangeBit-EraseBytes-
#1725082	REDUCE cov: 2101 ft: 13171 corp: 2989/337Kb lim: 540 exec/s: 21836 rss: 42Mb L: 150/538 MS: 1 EraseBytes-

thread '<unnamed>' (5356) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5356== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 2 CopyPart-InsertRepeatedBytes-; base unit: d07fbec9103387d55bc935a51570e7ecd3fbc022
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-110e6381c0ff156c41cf022d80aed921997de376

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-110e6381c0ff156c41cf022d80aed921997de376

Output of `std::fmt::Debug`:

	[48, 49, 49, 46, 52, 51, 46, 49, 50, 32, 120, 110, 45, 45, 102, 101, 108, 108, 108, 120, 110, 45, 49, 46, 52, 51, 46, 49, 50, 32, 120, 110, 45, 45, 102, 101, 108, 108, 108, 120, 110, 45, 45, 102, 101, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 104, 108, 108, 108, 108, 108, 108, 108, 108, 108, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 45, 102, 101, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 104, 108, 108, 108, 108, 108, 108, 108, 108, 108, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 112, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 49, 49, 49, 50, 45, 98, 120, 110, 45, 45, 102, 101, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 80, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 104, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 110, 108, 108, 108, 112, 108, 108, 108, 108, 108, 108, 108, 97, 46, 0, 4, 209, 156, 38, 42, 37, 37, 37, 43, 37, 37, 37, 37, 37, 37, 48, 52, 32, 203, 156, 56]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-110e6381c0ff156c41cf022d80aed921997de376

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-110e6381c0ff156c41cf022d80aed921997de376

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.kvyw9yCXhU corpus/dns_hosts_parse`
```
reasons:
```
15463-#1724916	REDUCE cov: 2101 ft: 13171 corp: 2989/337Kb lim: 540 exec/s: 22114 rss: 42Mb L: 203/538 MS: 2 ChangeBit-EraseBytes-
15464-#1725082	REDUCE cov: 2101 ft: 13171 corp: 2989/337Kb lim: 540 exec/s: 21836 rss: 42Mb L: 150/538 MS: 1 EraseBytes-
15465-
15466:thread '<unnamed>' (5356) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
15467-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
15468-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
15469-==5356== ERROR: libFuzzer: deadly signal
15470-NOTE: libFuzzer has rudimentary signal handlers.
15471-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
15472-SUMMARY: libFuzzer: deadly signal
15473-MS: 2 CopyPart-InsertRepeatedBytes-; base unit: d07fbec9103387d55bc935a51570e7ecd3fbc022
15474-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-110e6381c0ff156c41cf022d80aed921997de376
15475-
15476-────────────────────────────────────────────────────────────────────────────────
15477-
15478-Failing input:
15479-
15480-	artifacts/dns_hosts_parse/crash-110e6381c0ff156c41cf022d80aed921997de376
15481-
15482-Output of `std::fmt::Debug`:
15483-
15484-	[48, 49, 49, 46, 52, 51, 46, 49, 50, 32, 120, 110, 45, 45, 102, 101, 108, 108, 108, 120, 110, 45, 49, 46, 52, 51, 46, 49, 50, 32, 120, 110, 45, 45, 102, 101, 108, 108, 108, 120, 110, 45, 45, 102, 101, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 104, 108, 108, 108, 108, 108, 108, 108, 108, 108, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 45, 102, 101, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 104, 108, 108, 108, 108, 108, 108, 108, 108, 108, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 112, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 49, 49, 49, 50, 45, 98, 120, 110, 45, 45, 102, 101, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 80, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 104, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 108, 110, 108, 108, 108, 112, 108, 108, 108, 108, 108, 108, 108, 97, 46, 0, 4, 209, 156, 38, 42, 37, 37, 37, 43, 37, 37, 37, 37, 37, 37, 48, 52, 32, 203, 156, 56]
15485-
15486-Reproduce with:
15487-
15488-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-110e6381c0ff156c41cf022d80aed921997de376
15489-
15490-Minimize test case with:
15491-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.ZkR7CbQAJa corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 122
```
#61374	REDUCE cov: 44 ft: 64 corp: 23/645b lim: 531 exec/s: 0 rss: 42Mb L: 98/106 MS: 4 EraseBytes-CopyPart-ChangeBinInt-CopyPart-
#63950	REDUCE cov: 44 ft: 64 corp: 23/640b lim: 549 exec/s: 0 rss: 42Mb L: 93/106 MS: 1 EraseBytes-
#77542	REDUCE cov: 44 ft: 64 corp: 23/639b lim: 684 exec/s: 0 rss: 42Mb L: 29/106 MS: 2 ChangeByte-EraseBytes-
#88312	REDUCE cov: 44 ft: 64 corp: 23/635b lim: 783 exec/s: 0 rss: 42Mb L: 16/106 MS: 5 ChangeBit-CopyPart-ShuffleBytes-ChangeByte-EraseBytes-
#89334	REDUCE cov: 44 ft: 64 corp: 23/633b lim: 792 exec/s: 0 rss: 42Mb L: 91/106 MS: 2 EraseBytes-CopyPart-
#98330	REDUCE cov: 44 ft: 64 corp: 23/632b lim: 873 exec/s: 0 rss: 42Mb L: 90/106 MS: 1 EraseBytes-
#105312	REDUCE cov: 44 ft: 64 corp: 23/631b lim: 936 exec/s: 0 rss: 42Mb L: 89/106 MS: 2 ChangeBinInt-EraseBytes-
#106846	REDUCE cov: 44 ft: 64 corp: 23/630b lim: 945 exec/s: 0 rss: 42Mb L: 103/106 MS: 4 CrossOver-InsertByte-CopyPart-EraseBytes-
#111775	REDUCE cov: 44 ft: 64 corp: 23/608b lim: 990 exec/s: 0 rss: 42Mb L: 81/106 MS: 4 ChangeBinInt-InsertByte-CopyPart-EraseBytes-
#113036	REDUCE cov: 44 ft: 64 corp: 23/602b lim: 999 exec/s: 0 rss: 42Mb L: 75/106 MS: 1 EraseBytes-
#118844	REDUCE cov: 44 ft: 64 corp: 23/601b lim: 1056 exec/s: 0 rss: 42Mb L: 17/106 MS: 3 CMP-ChangeByte-EraseBytes- DE: "\000\000"-
#123871	REDUCE cov: 44 ft: 64 corp: 23/596b lim: 1106 exec/s: 0 rss: 42Mb L: 70/106 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#131294	REDUCE cov: 44 ft: 64 corp: 23/582b lim: 1176 exec/s: 0 rss: 42Mb L: 56/106 MS: 3 ChangeBit-CrossOver-EraseBytes-
#131296	REDUCE cov: 44 ft: 64 corp: 23/581b lim: 1176 exec/s: 0 rss: 42Mb L: 88/106 MS: 2 ChangeByte-EraseBytes-
#137517	REDUCE cov: 44 ft: 64 corp: 23/580b lim: 1236 exec/s: 0 rss: 42Mb L: 17/106 MS: 1 EraseBytes-
#187698	REDUCE cov: 44 ft: 64 corp: 23/579b lim: 1726 exec/s: 0 rss: 42Mb L: 87/106 MS: 1 EraseBytes-
#189006	REDUCE cov: 44 ft: 64 corp: 23/576b lim: 1736 exec/s: 0 rss: 42Mb L: 84/106 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#197500	REDUCE cov: 44 ft: 64 corp: 23/575b lim: 1816 exec/s: 0 rss: 42Mb L: 105/105 MS: 4 CopyPart-ChangeBinInt-ChangeByte-EraseBytes-
#199156	REDUCE cov: 44 ft: 64 corp: 23/571b lim: 1826 exec/s: 0 rss: 42Mb L: 52/105 MS: 1 EraseBytes-
#202813	REDUCE cov: 44 ft: 64 corp: 23/569b lim: 1856 exec/s: 0 rss: 42Mb L: 27/105 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#206177	REDUCE cov: 44 ft: 64 corp: 23/565b lim: 1886 exec/s: 0 rss: 42Mb L: 101/101 MS: 4 InsertByte-ChangeByte-EraseBytes-CMP- DE: "\001\000"-
#213068	REDUCE cov: 44 ft: 64 corp: 23/563b lim: 1946 exec/s: 0 rss: 42Mb L: 82/101 MS: 1 EraseBytes-
#214579	REDUCE cov: 44 ft: 64 corp: 23/562b lim: 1956 exec/s: 0 rss: 42Mb L: 81/101 MS: 1 EraseBytes-
#219165	REDUCE cov: 44 ft: 64 corp: 23/560b lim: 1996 exec/s: 0 rss: 42Mb L: 99/99 MS: 1 EraseBytes-
#224239	REDUCE cov: 44 ft: 64 corp: 23/558b lim: 2046 exec/s: 0 rss: 42Mb L: 14/99 MS: 4 ShuffleBytes-EraseBytes-EraseBytes-PersAutoDict- DE: "\001\000"-
#233105	REDUCE cov: 44 ft: 64 corp: 23/556b lim: 2133 exec/s: 0 rss: 42Mb L: 79/99 MS: 1 EraseBytes-
#234081	REDUCE cov: 44 ft: 64 corp: 23/554b lim: 2133 exec/s: 0 rss: 42Mb L: 97/97 MS: 1 EraseBytes-
#255743	REDUCE cov: 44 ft: 64 corp: 23/552b lim: 2342 exec/s: 0 rss: 42Mb L: 50/97 MS: 2 EraseBytes-CopyPart-
#262736	REDUCE cov: 44 ft: 64 corp: 23/548b lim: 2408 exec/s: 0 rss: 42Mb L: 20/97 MS: 3 CopyPart-CMP-EraseBytes- DE: ",\000\000\000\000\000\000\000"-
#266533	REDUCE cov: 44 ft: 64 corp: 23/543b lim: 2441 exec/s: 0 rss: 42Mb L: 92/92 MS: 2 EraseBytes-CrossOver-
#269752	REDUCE cov: 44 ft: 64 corp: 23/512b lim: 2463 exec/s: 0 rss: 42Mb L: 61/79 MS: 4 ChangeBit-ChangeBit-EraseBytes-CopyPart-
#270488	REDUCE cov: 44 ft: 64 corp: 23/510b lim: 2463 exec/s: 0 rss: 42Mb L: 59/79 MS: 1 EraseBytes-
#272349	REDUCE cov: 44 ft: 64 corp: 23/509b lim: 2474 exec/s: 0 rss: 42Mb L: 78/78 MS: 1 EraseBytes-
#273761	REDUCE cov: 44 ft: 64 corp: 23/507b lim: 2485 exec/s: 0 rss: 42Mb L: 48/78 MS: 2 ChangeBit-EraseBytes-
#278551	REDUCE cov: 44 ft: 64 corp: 23/506b lim: 2529 exec/s: 0 rss: 42Mb L: 58/78 MS: 5 CopyPart-ChangeByte-ChangeBinInt-ChangeByte-EraseBytes-
#280432	REDUCE cov: 44 ft: 64 corp: 23/505b lim: 2540 exec/s: 0 rss: 42Mb L: 77/77 MS: 1 EraseBytes-
#281614	REDUCE cov: 44 ft: 64 corp: 23/501b lim: 2551 exec/s: 0 rss: 42Mb L: 54/77 MS: 2 ChangeBinInt-EraseBytes-
#283999	REDUCE cov: 44 ft: 64 corp: 23/498b lim: 2573 exec/s: 0 rss: 42Mb L: 17/77 MS: 5 CrossOver-ChangeBit-ShuffleBytes-ChangeBit-EraseBytes-
#329965	REDUCE cov: 44 ft: 64 corp: 23/494b lim: 3024 exec/s: 0 rss: 42Mb L: 50/77 MS: 1 EraseBytes-
#360920	REDUCE cov: 44 ft: 64 corp: 23/493b lim: 3332 exec/s: 0 rss: 42Mb L: 49/77 MS: 5 PersAutoDict-CopyPart-ChangeBinInt-InsertByte-EraseBytes- DE: "\001\000"-
#396073	REDUCE cov: 44 ft: 64 corp: 23/490b lim: 3673 exec/s: 0 rss: 42Mb L: 45/77 MS: 3 ChangeBit-EraseBytes-CrossOver-
#402325	REDUCE cov: 44 ft: 64 corp: 23/489b lim: 3728 exec/s: 0 rss: 42Mb L: 44/77 MS: 2 EraseBytes-ShuffleBytes-
#452634	REDUCE cov: 44 ft: 64 corp: 23/487b lim: 4096 exec/s: 0 rss: 42Mb L: 58/77 MS: 4 EraseBytes-ShuffleBytes-InsertByte-CrossOver-
#454727	REDUCE cov: 44 ft: 64 corp: 23/474b lim: 4096 exec/s: 0 rss: 42Mb L: 45/77 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#462633	REDUCE cov: 44 ft: 64 corp: 23/472b lim: 4096 exec/s: 0 rss: 42Mb L: 43/77 MS: 1 EraseBytes-
#466709	REDUCE cov: 44 ft: 64 corp: 23/470b lim: 4096 exec/s: 0 rss: 42Mb L: 41/77 MS: 1 EraseBytes-
#467587	REDUCE cov: 44 ft: 64 corp: 23/469b lim: 4096 exec/s: 0 rss: 42Mb L: 48/77 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#473303	REDUCE cov: 44 ft: 64 corp: 23/467b lim: 4096 exec/s: 0 rss: 42Mb L: 39/77 MS: 1 EraseBytes-
#478144	REDUCE cov: 44 ft: 64 corp: 23/465b lim: 4096 exec/s: 0 rss: 42Mb L: 46/77 MS: 1 EraseBytes-
#488211	REDUCE cov: 44 ft: 64 corp: 23/464b lim: 4096 exec/s: 0 rss: 42Mb L: 45/77 MS: 2 ChangeByte-EraseBytes-
#491094	REDUCE cov: 44 ft: 64 corp: 23/462b lim: 4096 exec/s: 0 rss: 42Mb L: 15/77 MS: 3 CopyPart-ShuffleBytes-EraseBytes-
#514577	REDUCE cov: 44 ft: 64 corp: 23/458b lim: 4096 exec/s: 0 rss: 42Mb L: 35/77 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#549126	REDUCE cov: 44 ft: 64 corp: 23/452b lim: 4096 exec/s: 0 rss: 42Mb L: 21/77 MS: 4 PersAutoDict-CopyPart-PersAutoDict-EraseBytes- DE: "\377\377"-"\001\000"-
#564088	REDUCE cov: 44 ft: 64 corp: 23/451b lim: 4096 exec/s: 0 rss: 42Mb L: 34/77 MS: 2 InsertByte-EraseBytes-
#570025	REDUCE cov: 44 ft: 64 corp: 23/450b lim: 4096 exec/s: 0 rss: 42Mb L: 33/77 MS: 2 ChangeBinInt-EraseBytes-
#667382	REDUCE cov: 44 ft: 64 corp: 23/449b lim: 4096 exec/s: 0 rss: 42Mb L: 21/77 MS: 2 EraseBytes-CopyPart-
#723398	REDUCE cov: 44 ft: 64 corp: 23/448b lim: 4096 exec/s: 0 rss: 42Mb L: 20/77 MS: 1 EraseBytes-
#921771	REDUCE cov: 44 ft: 64 corp: 23/447b lim: 4096 exec/s: 0 rss: 42Mb L: 19/77 MS: 3 ShuffleBytes-EraseBytes-PersAutoDict- DE: "\001\000"-
#1039830	REDUCE cov: 44 ft: 64 corp: 23/444b lim: 4096 exec/s: 0 rss: 42Mb L: 30/77 MS: 4 CMP-PersAutoDict-CrossOver-EraseBytes- DE: "b\000\000\000\000\000\000\000"-"\377\377"-
#1091041	REDUCE cov: 44 ft: 64 corp: 23/443b lim: 4096 exec/s: 0 rss: 42Mb L: 29/77 MS: 1 EraseBytes-
#4194304	pulse  cov: 44 ft: 64 corp: 23/443b lim: 4096 exec/s: 1398101 rss: 42Mb
#4765260	REDUCE cov: 44 ft: 64 corp: 23/441b lim: 4096 exec/s: 1588420 rss: 42Mb L: 31/77 MS: 2 EraseBytes-ChangeBit-
#4791433	REDUCE cov: 44 ft: 64 corp: 23/435b lim: 4096 exec/s: 1597144 rss: 42Mb L: 25/77 MS: 3 PersAutoDict-ChangeBinInt-EraseBytes- DE: "\001\000"-
#5122725	REDUCE cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1707575 rss: 42Mb L: 23/77 MS: 2 EraseBytes-CrossOver-
#8388608	pulse  cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1398101 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1398101 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1398101 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1398101 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1383687 rss: 42Mb
#166006599	DONE   cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1371955 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 2131141
"\377\377" # Uses: 2225417
"\001\000" # Uses: 2226037
"\000\000\000\000\000\000\000\014" # Uses: 2130620
"\000\000" # Uses: 2220717
",\000\000\000\000\000\000\000" # Uses: 2124406
"b\000\000\000\000\000\000\000" # Uses: 2112251
###### End of recommended dictionary. ######
Done 166006599 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.ZkR7CbQAJa corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.pHV9rm5p47 corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#16380851	REDUCE cov: 245 ft: 677 corp: 121/11007b lim: 4096 exec/s: 212738 rss: 43Mb L: 97/660 MS: 1 EraseBytes-
#16484654	REDUCE cov: 245 ft: 677 corp: 121/11002b lim: 4096 exec/s: 211341 rss: 43Mb L: 192/660 MS: 3 ChangeByte-InsertRepeatedBytes-EraseBytes-
#16777216	pulse  cov: 245 ft: 677 corp: 121/11002b lim: 4096 exec/s: 212369 rss: 43Mb
#17256207	REDUCE cov: 245 ft: 677 corp: 121/11001b lim: 4096 exec/s: 213039 rss: 43Mb L: 82/660 MS: 3 CopyPart-CMP-EraseBytes- DE: "D\000"-
#17289147	REDUCE cov: 245 ft: 677 corp: 121/10986b lim: 4096 exec/s: 210843 rss: 43Mb L: 10/660 MS: 5 EraseBytes-ChangeByte-ChangeBinInt-EraseBytes-CopyPart-
#17853524	REDUCE cov: 245 ft: 677 corp: 121/10961b lim: 4096 exec/s: 212541 rss: 43Mb L: 60/660 MS: 2 InsertByte-EraseBytes-
#18028853	REDUCE cov: 245 ft: 678 corp: 122/12262b lim: 4096 exec/s: 212104 rss: 43Mb L: 1301/1301 MS: 4 CopyPart-InsertByte-ShuffleBytes-CopyPart-
#18048620	NEW    cov: 245 ft: 686 corp: 123/14026b lim: 4096 exec/s: 212336 rss: 43Mb L: 1764/1764 MS: 2 CopyPart-EraseBytes-
#18097133	REDUCE cov: 245 ft: 686 corp: 123/13734b lim: 4096 exec/s: 212907 rss: 43Mb L: 1472/1472 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#18289721	REDUCE cov: 245 ft: 686 corp: 123/13732b lim: 4096 exec/s: 212671 rss: 43Mb L: 119/1472 MS: 3 EraseBytes-InsertByte-PersAutoDict- DE: "\000\000\000\377"-
#18415692	REDUCE cov: 245 ft: 686 corp: 123/13731b lim: 4096 exec/s: 211674 rss: 43Mb L: 65/1472 MS: 1 EraseBytes-
#18432535	REDUCE cov: 245 ft: 686 corp: 123/13707b lim: 4096 exec/s: 211868 rss: 43Mb L: 36/1472 MS: 3 ChangeBinInt-ShuffleBytes-EraseBytes-
#18541166	REDUCE cov: 245 ft: 686 corp: 123/13705b lim: 4096 exec/s: 213116 rss: 43Mb L: 58/1472 MS: 1 EraseBytes-
#19412490	REDUCE cov: 245 ft: 686 corp: 123/13703b lim: 4096 exec/s: 213324 rss: 43Mb L: 34/1472 MS: 4 ChangeByte-ChangeBit-EraseBytes-CopyPart-
#19449174	NEW    cov: 247 ft: 690 corp: 124/13806b lim: 4096 exec/s: 211404 rss: 43Mb L: 103/1472 MS: 4 ShuffleBytes-ChangeBinInt-CopyPart-EraseBytes-
#19786481	REDUCE cov: 247 ft: 690 corp: 124/13805b lim: 4096 exec/s: 212757 rss: 43Mb L: 213/1472 MS: 2 ChangeBit-EraseBytes-
#20337013	REDUCE cov: 247 ft: 690 corp: 124/13798b lim: 4096 exec/s: 211843 rss: 43Mb L: 21/1472 MS: 2 EraseBytes-CopyPart-
#20462560	REDUCE cov: 247 ft: 690 corp: 124/13793b lim: 4096 exec/s: 213151 rss: 43Mb L: 29/1472 MS: 2 EraseBytes-PersAutoDict- DE: "\325\000"-
#21897888	REDUCE cov: 247 ft: 690 corp: 124/13713b lim: 4096 exec/s: 212600 rss: 43Mb L: 112/1472 MS: 3 CrossOver-ChangeBit-EraseBytes-
#22933790	REDUCE cov: 247 ft: 690 corp: 124/13711b lim: 4096 exec/s: 212349 rss: 43Mb L: 27/1472 MS: 2 ChangeBinInt-EraseBytes-
#22933891	REDUCE cov: 247 ft: 690 corp: 124/13706b lim: 4096 exec/s: 212350 rss: 43Mb L: 22/1472 MS: 1 EraseBytes-
#23019905	REDUCE cov: 247 ft: 690 corp: 124/13668b lim: 4096 exec/s: 213147 rss: 43Mb L: 1434/1434 MS: 4 ChangeBit-ChangeBinInt-ShuffleBytes-EraseBytes-
#23140403	REDUCE cov: 247 ft: 690 corp: 124/13667b lim: 4096 exec/s: 214262 rss: 43Mb L: 81/1434 MS: 3 EraseBytes-ShuffleBytes-CopyPart-
#23569199	REDUCE cov: 247 ft: 690 corp: 124/13656b lim: 4096 exec/s: 214265 rss: 43Mb L: 1423/1423 MS: 1 EraseBytes-
#23809527	REDUCE cov: 247 ft: 690 corp: 124/13655b lim: 4096 exec/s: 212585 rss: 43Mb L: 21/1423 MS: 3 EraseBytes-InsertByte-ShuffleBytes-
#23836654	REDUCE cov: 247 ft: 690 corp: 124/13651b lim: 4096 exec/s: 212827 rss: 43Mb L: 257/1423 MS: 2 CopyPart-EraseBytes-
#24301572	REDUCE cov: 247 ft: 690 corp: 124/13643b lim: 4096 exec/s: 213171 rss: 43Mb L: 104/1423 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#24356188	REDUCE cov: 247 ft: 690 corp: 124/13639b lim: 4096 exec/s: 213650 rss: 43Mb L: 61/1423 MS: 1 EraseBytes-
#24895859	REDUCE cov: 247 ft: 690 corp: 124/13638b lim: 4096 exec/s: 214619 rss: 43Mb L: 1422/1422 MS: 1 EraseBytes-
#25793769	DONE   cov: 247 ft: 690 corp: 124/13638b lim: 4096 exec/s: 213171 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\350\312" # Uses: 58573
"\001\000" # Uses: 58454
"\001\000\000\000\000\000\000\004" # Uses: 58255
"\037\000\000\000\000\000\000\000" # Uses: 58442
"\034\000\000\000\000\000\000\000" # Uses: 58415
"\000\000" # Uses: 58536
"\001\000\000\000" # Uses: 58508
"\000\000\000\000\000\000\000\000" # Uses: 58501
"\003Xww\006google\003com\000\000\001\000\001" # Uses: 57842
"\233\000\000\000\000\000\000\000" # Uses: 58078
"\003www\006google\003\300\014\000\005\000\001com\000\000\001\000\001" # Uses: 57146
"\376\377\377\221" # Uses: 58414
"\003www\006google\003co\014\000\005\000\000\001" # Uses: 57827
"\003www\006woogle\003com\000\000\001\000\001" # Uses: 57946
"\003www\006google\003\001\000\001\000\000\000\344\000" # Uses: 57926
"\377\377\377\372" # Uses: 57963
"\030\000\000\000\000\000\000\000" # Uses: 57922
"\003wlw\006google\003\300\014\000\005\000\001com\000\000\001\000\001" # Uses: 57005
"\000\000\000\000\000\000^2" # Uses: 57801
"\000\000\000\377" # Uses: 58183
"\001\000\000\000\000\000\0002" # Uses: 57738
"\001\000\000\000\000\000\000\344" # Uses: 57669
"\000\000\000\330" # Uses: 57290
"\000\000\000\000" # Uses: 57380
"\003\037ww\006google\003com\000\000\001\000\001" # Uses: 57058
"\000\012" # Uses: 57576
"\210\377\377\377" # Uses: 56888
"\001\000\000\000\000\000\000\000" # Uses: 56204
"\000\000\000\222" # Uses: 56153
"\000\000\000\366" # Uses: 55234
"\000\366" # Uses: 55197
"\010\000" # Uses: 53191
"\367\000\000\000" # Uses: 52024
"\003wwt\006google\003com\000\000\001\000\001" # Uses: 47539
"\007\000\000\000\000\000\000\000" # Uses: 47108
"\377\377\377\377" # Uses: 43560
"\325\000" # Uses: 38433
"-\000" # Uses: 36734
"\003\010\000w\006google\003\300\014\000\005\000\001com\000\000\001\000\001" # Uses: 35871
"\003www\006google\003com\000\000\001\000\001" # Uses: 35255
"\335k\001\000\000\000\000\000" # Uses: 35232
"\377\377" # Uses: 33519
"\010\000\000\000\000\000\000\000" # Uses: 33507
"\001\000\000\000\000\000\201\003" # Uses: 30319
"\004n\341me\004test\000\000\034\000\001" # Uses: 23998
"\003www\006go\334gle\003com\000\000\001\000\001" # Uses: 22036
"D\000" # Uses: 16576
###### End of recommended dictionary. ######
Done 25793769 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.pHV9rm5p47 corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.JIPqESNIAs corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 122
```
#16899071	REDUCE cov: 101 ft: 290 corp: 67/2291b lim: 4096 exec/s: 994063 rss: 42Mb L: 19/132 MS: 5 CMP-CrossOver-EraseBytes-EraseBytes-ChangeBit- DE: "\000\000\000\000\000\000\000\016"-
#16912702	REDUCE cov: 101 ft: 290 corp: 67/2290b lim: 4096 exec/s: 994864 rss: 42Mb L: 18/132 MS: 1 EraseBytes-
#19599500	REDUCE cov: 101 ft: 290 corp: 67/2289b lim: 4096 exec/s: 979975 rss: 42Mb L: 49/132 MS: 3 EraseBytes-ChangeByte-CopyPart-
#20552669	REDUCE cov: 101 ft: 290 corp: 67/2281b lim: 4096 exec/s: 978698 rss: 42Mb L: 10/132 MS: 4 ChangeByte-EraseBytes-ChangeBinInt-ChangeBit-
#20555272	REDUCE cov: 101 ft: 290 corp: 67/2280b lim: 4096 exec/s: 978822 rss: 42Mb L: 9/132 MS: 3 InsertByte-ChangeBit-EraseBytes-
#22232047	REDUCE cov: 101 ft: 290 corp: 67/2279b lim: 4096 exec/s: 966610 rss: 42Mb L: 8/132 MS: 5 ChangeByte-ChangeBit-ChangeByte-CrossOver-EraseBytes-
#22254750	REDUCE cov: 101 ft: 290 corp: 67/2278b lim: 4096 exec/s: 967597 rss: 42Mb L: 49/132 MS: 3 EraseBytes-InsertByte-ChangeBinInt-
#23034822	REDUCE cov: 101 ft: 290 corp: 67/2275b lim: 4096 exec/s: 959784 rss: 42Mb L: 47/132 MS: 2 CrossOver-EraseBytes-
#23093144	REDUCE cov: 101 ft: 290 corp: 67/2274b lim: 4096 exec/s: 962214 rss: 42Mb L: 46/132 MS: 2 CopyPart-EraseBytes-
#23339666	REDUCE cov: 101 ft: 290 corp: 67/2273b lim: 4096 exec/s: 972486 rss: 42Mb L: 45/132 MS: 2 CrossOver-EraseBytes-
#25173193	REDUCE cov: 101 ft: 290 corp: 67/2266b lim: 4096 exec/s: 968199 rss: 42Mb L: 35/132 MS: 2 ChangeByte-EraseBytes-
#33554432	pulse  cov: 101 ft: 290 corp: 67/2266b lim: 4096 exec/s: 958698 rss: 42Mb
#33800500	REDUCE cov: 101 ft: 290 corp: 67/2265b lim: 4096 exec/s: 965728 rss: 42Mb L: 44/132 MS: 2 ChangeBit-EraseBytes-
#33867071	REDUCE cov: 101 ft: 290 corp: 67/2264b lim: 4096 exec/s: 967630 rss: 42Mb L: 43/132 MS: 1 EraseBytes-
#37951460	REDUCE cov: 101 ft: 290 corp: 67/2263b lim: 4096 exec/s: 973114 rss: 42Mb L: 42/132 MS: 4 EraseBytes-PersAutoDict-CrossOver-ChangeBit- DE: "\000\006"-
#40230064	REDUCE cov: 101 ft: 290 corp: 67/2258b lim: 4096 exec/s: 957858 rss: 42Mb L: 45/132 MS: 4 InsertByte-PersAutoDict-ChangeBinInt-EraseBytes- DE: "@\000"-
#42070092	REDUCE cov: 101 ft: 290 corp: 67/2256b lim: 4096 exec/s: 956138 rss: 42Mb L: 21/132 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#42119449	REDUCE cov: 101 ft: 290 corp: 67/2249b lim: 4096 exec/s: 957260 rss: 42Mb L: 14/132 MS: 2 InsertByte-EraseBytes-
#42220612	REDUCE cov: 101 ft: 290 corp: 67/2247b lim: 4096 exec/s: 959559 rss: 42Mb L: 12/132 MS: 3 PersAutoDict-CopyPart-EraseBytes- DE: "\004\000"-
#42423388	REDUCE cov: 101 ft: 290 corp: 67/2246b lim: 4096 exec/s: 964167 rss: 42Mb L: 11/132 MS: 1 EraseBytes-
#44304271	REDUCE cov: 101 ft: 290 corp: 67/2245b lim: 4096 exec/s: 963136 rss: 42Mb L: 17/132 MS: 5 ShuffleBytes-CopyPart-CrossOver-EraseBytes-PersAutoDict- DE: "\000\006"-
#44308807	REDUCE cov: 101 ft: 290 corp: 67/2240b lim: 4096 exec/s: 963234 rss: 42Mb L: 12/132 MS: 1 EraseBytes-
#44311943	REDUCE cov: 101 ft: 290 corp: 67/2237b lim: 4096 exec/s: 963303 rss: 42Mb L: 9/132 MS: 1 EraseBytes-
#44321216	REDUCE cov: 101 ft: 290 corp: 67/2236b lim: 4096 exec/s: 963504 rss: 42Mb L: 5/132 MS: 3 EraseBytes-ChangeBinInt-InsertByte-
#44339647	REDUCE cov: 101 ft: 290 corp: 67/2235b lim: 4096 exec/s: 963905 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#44401481	REDUCE cov: 101 ft: 290 corp: 67/2234b lim: 4096 exec/s: 965249 rss: 42Mb L: 5/132 MS: 4 ChangeBinInt-ChangeByte-ChangeBinInt-EraseBytes-
#46065712	REDUCE cov: 101 ft: 290 corp: 67/2230b lim: 4096 exec/s: 959702 rss: 42Mb L: 45/132 MS: 3 ShuffleBytes-EraseBytes-CrossOver-
#46791746	REDUCE cov: 101 ft: 290 corp: 67/2229b lim: 4096 exec/s: 954933 rss: 42Mb L: 41/132 MS: 4 EraseBytes-PersAutoDict-PersAutoDict-ChangeBinInt- DE: "\000\006"-"@\000"-
#46797152	REDUCE cov: 101 ft: 290 corp: 67/2226b lim: 4096 exec/s: 955043 rss: 42Mb L: 38/132 MS: 1 EraseBytes-
#46804244	REDUCE cov: 101 ft: 290 corp: 67/2224b lim: 4096 exec/s: 955188 rss: 42Mb L: 36/132 MS: 2 EraseBytes-PersAutoDict- DE: "\000\006"-
#46809327	REDUCE cov: 101 ft: 290 corp: 67/2223b lim: 4096 exec/s: 955292 rss: 42Mb L: 35/132 MS: 3 ChangeByte-EraseBytes-ShuffleBytes-
#48314567	REDUCE cov: 101 ft: 290 corp: 67/2217b lim: 4096 exec/s: 966291 rss: 42Mb L: 39/132 MS: 5 ChangeByte-ChangeByte-ChangeBinInt-EraseBytes-PersAutoDict- DE: "\004\000"-
#48320263	REDUCE cov: 101 ft: 290 corp: 67/2215b lim: 4096 exec/s: 966405 rss: 42Mb L: 37/132 MS: 1 EraseBytes-
#54015001	REDUCE cov: 101 ft: 290 corp: 67/2205b lim: 4096 exec/s: 964553 rss: 42Mb L: 12/132 MS: 3 ShuffleBytes-EraseBytes-ChangeBit-
#60477368	REDUCE cov: 101 ft: 290 corp: 67/2201b lim: 4096 exec/s: 959958 rss: 42Mb L: 31/132 MS: 2 ChangeBinInt-EraseBytes-
#60490734	REDUCE cov: 101 ft: 290 corp: 67/2200b lim: 4096 exec/s: 960170 rss: 42Mb L: 30/132 MS: 1 EraseBytes-
#60537285	REDUCE cov: 101 ft: 290 corp: 67/2199b lim: 4096 exec/s: 960909 rss: 42Mb L: 29/132 MS: 1 EraseBytes-
#60880063	REDUCE cov: 101 ft: 290 corp: 67/2198b lim: 4096 exec/s: 966350 rss: 42Mb L: 17/132 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#60883739	REDUCE cov: 101 ft: 290 corp: 67/2197b lim: 4096 exec/s: 966408 rss: 42Mb L: 16/132 MS: 1 EraseBytes-
#60890005	REDUCE cov: 101 ft: 290 corp: 67/2195b lim: 4096 exec/s: 966508 rss: 42Mb L: 14/132 MS: 1 EraseBytes-
#60893611	REDUCE cov: 101 ft: 290 corp: 67/2193b lim: 4096 exec/s: 966565 rss: 42Mb L: 12/132 MS: 1 EraseBytes-
#64812474	REDUCE cov: 101 ft: 290 corp: 67/2192b lim: 4096 exec/s: 967350 rss: 42Mb L: 10/132 MS: 3 ShuffleBytes-EraseBytes-ShuffleBytes-
#65521204	REDUCE cov: 101 ft: 290 corp: 67/2191b lim: 4096 exec/s: 963547 rss: 42Mb L: 9/132 MS: 5 ChangeBit-ChangeBit-CopyPart-EraseBytes-InsertByte-
#67108864	pulse  cov: 101 ft: 290 corp: 67/2191b lim: 4096 exec/s: 958698 rss: 42Mb
#67639119	REDUCE cov: 101 ft: 290 corp: 67/2188b lim: 4096 exec/s: 966273 rss: 42Mb L: 18/132 MS: 5 CrossOver-ChangeBit-InsertByte-EraseBytes-CrossOver-
#67640546	REDUCE cov: 101 ft: 290 corp: 67/2186b lim: 4096 exec/s: 966293 rss: 42Mb L: 16/132 MS: 2 ShuffleBytes-EraseBytes-
#67641442	REDUCE cov: 101 ft: 290 corp: 67/2184b lim: 4096 exec/s: 966306 rss: 42Mb L: 14/132 MS: 1 EraseBytes-
#67644883	REDUCE cov: 101 ft: 290 corp: 67/2183b lim: 4096 exec/s: 966355 rss: 42Mb L: 13/132 MS: 1 EraseBytes-
#67701459	REDUCE cov: 101 ft: 290 corp: 67/2182b lim: 4096 exec/s: 967163 rss: 42Mb L: 12/132 MS: 1 EraseBytes-
#68376190	REDUCE cov: 101 ft: 290 corp: 67/2180b lim: 4096 exec/s: 963044 rss: 42Mb L: 10/132 MS: 5 CrossOver-CopyPart-ChangeBit-CopyPart-EraseBytes-
#68380857	REDUCE cov: 101 ft: 290 corp: 67/2178b lim: 4096 exec/s: 963110 rss: 42Mb L: 8/132 MS: 2 CopyPart-EraseBytes-
#71190126	REDUCE cov: 101 ft: 290 corp: 67/2176b lim: 4096 exec/s: 962028 rss: 42Mb L: 27/132 MS: 4 CMP-ChangeBit-ChangeBit-EraseBytes- DE: "\001\000\000\021"-
#90078678	REDUCE cov: 101 ft: 290 corp: 67/2175b lim: 4096 exec/s: 968587 rss: 42Mb L: 36/132 MS: 2 EraseBytes-CrossOver-
#90080750	REDUCE cov: 101 ft: 290 corp: 67/2170b lim: 4096 exec/s: 968610 rss: 42Mb L: 31/132 MS: 2 ChangeBit-EraseBytes-
#90085982	REDUCE cov: 101 ft: 290 corp: 67/2167b lim: 4096 exec/s: 968666 rss: 42Mb L: 28/132 MS: 2 CrossOver-EraseBytes-
#90192348	REDUCE cov: 101 ft: 290 corp: 67/2166b lim: 4096 exec/s: 969810 rss: 42Mb L: 27/132 MS: 1 EraseBytes-
#92924162	REDUCE cov: 101 ft: 290 corp: 67/2165b lim: 4096 exec/s: 967960 rss: 42Mb L: 19/132 MS: 4 InsertByte-ChangeBinInt-ChangeBinInt-EraseBytes-
#94585406	REDUCE cov: 101 ft: 290 corp: 67/2161b lim: 4096 exec/s: 965157 rss: 42Mb L: 45/132 MS: 4 ChangeByte-CMP-EraseBytes-ChangeBit- DE: "\377\377\377\005"-
#94594923	REDUCE cov: 101 ft: 290 corp: 67/2160b lim: 4096 exec/s: 965254 rss: 42Mb L: 26/132 MS: 2 EraseBytes-ChangeBit-
#96811348	REDUCE cov: 101 ft: 290 corp: 67/2157b lim: 4096 exec/s: 968113 rss: 42Mb L: 9/132 MS: 5 ChangeByte-PersAutoDict-InsertByte-EraseBytes-EraseBytes- DE: "\001\000\000\021"-
#109139553	REDUCE cov: 101 ft: 290 corp: 67/2144b lim: 4096 exec/s: 965836 rss: 42Mb L: 9/132 MS: 5 EraseBytes-ChangeByte-EraseBytes-CrossOver-ChangeBinInt-
#114085441	REDUCE cov: 101 ft: 290 corp: 67/2143b lim: 4096 exec/s: 966825 rss: 42Mb L: 11/132 MS: 3 EraseBytes-CrossOver-ChangeBit-
#114094527	REDUCE cov: 101 ft: 290 corp: 67/2142b lim: 4096 exec/s: 966902 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#116911412	DONE   cov: 101 ft: 290 corp: 67/2142b lim: 4096 exec/s: 966210 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 1003889
"\377\377\377\377" # Uses: 1018499
"\200\000\000\000" # Uses: 1016846
"\000\000\000\000\000\000\000)" # Uses: 1004417
"\034\000\000\300" # Uses: 999250
"\000\006" # Uses: 996476
"\004\000" # Uses: 894906
"@\000" # Uses: 892183
"\021\000\000\000\000\000\000\000" # Uses: 881011
"\377\377\377\001" # Uses: 889573
"\000\000\000\000\000\000\000\016" # Uses: 794245
"\001\000\000\021" # Uses: 342794
"\377\377\377\005" # Uses: 160680
###### End of recommended dictionary. ######
Done 116911412 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.JIPqESNIAs corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.96CzXfwpKZ corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"[\000\000\000" # Uses: 1131
"\001\000\000\376" # Uses: 1278
"\000\000\000\035" # Uses: 1194
"h\000\000\000\000\000\000\000" # Uses: 1188
")\000\000\000\000\000\000\000" # Uses: 1176
"\006\000\000\000" # Uses: 1197
"\003\000\000\000\000\000\000\000" # Uses: 1182
"\001\003" # Uses: 1219
"\004\000\000\000\000\000\000\000" # Uses: 1176
"\377\377\377\377\377\377\377\037" # Uses: 1108
"\004\000\000\000" # Uses: 1225
"s\000\000\000\000\000\000\000" # Uses: 1192
"\001\000\000\000\000\000\000\374" # Uses: 1154
"\000\003" # Uses: 1143
"\000\000\000\361" # Uses: 1110
"\013\000\000\000\000\000\000\000" # Uses: 1175
"\376\376\000\000" # Uses: 1093
"\001\000\000\000\000\000\000\315" # Uses: 1095
"\200\000\000\000\000\000\000\003" # Uses: 1115
"\377\001" # Uses: 1081
"\000\000\000\000\000\000\000 " # Uses: 1075
"\007\000\000\000\000\000\000\000" # Uses: 1055
"\002\000" # Uses: 1051
"\000\000\0004" # Uses: 1033
",\000" # Uses: 947
"\377\000\000\000" # Uses: 961
"VUUUUUU\005" # Uses: 1048
"X\000\000\000\000\000\000\000" # Uses: 1026
"\376\000\000\000\000\000\000\000" # Uses: 1013
"\371\377\377\377" # Uses: 996
"\\\000\000\000\000\000\000\000" # Uses: 933
"\341\000\000\000\000\000\000\000" # Uses: 925
"\334\002\000\000\000\000\000\000" # Uses: 964
"\376\030\007\377" # Uses: 893
"\000\371\000\000" # Uses: 887
"\000\000\000\000\000\000\003\000" # Uses: 886
"\026\000" # Uses: 842
"\223\000" # Uses: 811
"\000\000\000\000\000\000\000\300" # Uses: 783
"\000\000\000\000\000\000\000Q" # Uses: 802
"\011\000" # Uses: 782
"\374\000\000\000" # Uses: 792
":\000" # Uses: 761
"\377\377\377\377\377\377\000\000" # Uses: 782
"\001\000\000\000\000\000\000\001" # Uses: 726
"\227\001\000\000\000\000\000\000" # Uses: 752
"\377\377\377\377\377\377\377\262" # Uses: 721
"S\000\000\000\000\000\000\000" # Uses: 686
"\001\014\000\000\000\000\000\000" # Uses: 679
"\016\000\000\000" # Uses: 662
"\003\000" # Uses: 645
"\001\000\000\000\000\000\000\005" # Uses: 572
"\0018" # Uses: 653
"\000\000\000\000\000\000\000\200" # Uses: 500
"\377\007\002\376" # Uses: 500
"\001\352\377\377" # Uses: 536
"\001\000\000\010" # Uses: 477
"\017\377\377\377\377\377\377\377" # Uses: 465
"\377\377\377x" # Uses: 430
"\001\000\000\\" # Uses: 439
"\023\000\000\000\000\000\000\000" # Uses: 353
"\000\000\000\000\000\000\000I" # Uses: 296
"\034\000\000\000\000\000\000\000" # Uses: 303
"\376\377\377\377\377\377\377\377" # Uses: 279
"~\377\377\377\377\377\377\370" # Uses: 239
"\001\000\000\000" # Uses: 227
"\000\000\020\000" # Uses: 225
"\377\377\377\377\377\377\377$" # Uses: 195
"<\000\000\000\000\000\000\000" # Uses: 195
"\201\000\000\000\000\000\000\001" # Uses: 155
"\033\000\000\000\000\000\000\000" # Uses: 157
"[\000\000\000\000\000\000\000" # Uses: 166
"\005\000\000\000" # Uses: 144
"\001\000\000\023" # Uses: 122
"\377\003" # Uses: 88
"\001\014" # Uses: 52
"R\000\000\000" # Uses: 36
"\022\000" # Uses: 22
###### End of recommended dictionary. ######
Done 1508696 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.96CzXfwpKZ corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.LR9LjDwf6T corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\005z\004\005\005" # Uses: 272
"\377\377\377\377\377\377\377\002" # Uses: 281
"\377\377\000\360" # Uses: 239
"\005\005\223" # Uses: 234
"\362\377\377\377\377\377\377\177" # Uses: 246
"\001\000\000\000\000\000\000\013" # Uses: 233
"===0===================\005\005\005GET\000\017www.e~ampl\377\377\377\377" # Uses: 244
"1A#\000\000\000\000\000" # Uses: 222
"\000\000\000\000\000\000\000\012" # Uses: 230
"\026\000" # Uses: 261
"\001\000\000\000\000\000\000\020" # Uses: 216
"\005\005\005E\005" # Uses: 227
"\020\006" # Uses: 230
"\000\001" # Uses: 211
"!\000\000\000\000\000\000\000" # Uses: 204
"\000\000\000\000\000\000\000\017" # Uses: 216
"\003\000\000\000" # Uses: 207
"\001\000\000\000\000\000\000\010" # Uses: 201
"\001\027" # Uses: 215
"<\335\261/\000\000\000\000" # Uses: 210
"\000\005\005\005\005" # Uses: 196
"?\000" # Uses: 208
"\377\342" # Uses: 161
"\000\000\000\000\000\000\000\007" # Uses: 193
"\005\005\005\243\005" # Uses: 190
"\001\000\000Q" # Uses: 178
"00000000000;00000000\000\000\000\000\000\000\000\000\000\000\000\000" # Uses: 201
"\001\000\000\002" # Uses: 178
"\012\000\000\000\000\000\000\000" # Uses: 180
"\377K" # Uses: 170
"\026\000\000\000\000\000\000\000" # Uses: 157
"\177\000" # Uses: 177
"\377\377\377\001" # Uses: 157
"\005\005%\005\005" # Uses: 139
"5 \005\005\005" # Uses: 144
"\0011" # Uses: 161
"M\000" # Uses: 151
"\377=" # Uses: 147
"\011\011\011\0110====" # Uses: 135
"\005\005\005\005z" # Uses: 138
"\000\000\000\000\000\000\000=" # Uses: 123
"\033\000\000\000" # Uses: 142
"\334T\020\000\000\000\000\000" # Uses: 141
"\005\001" # Uses: 160
"\377\030" # Uses: 125
"\001\000\000\013" # Uses: 138
"\013\000\000\000\000\000\000\000" # Uses: 131
"\377\377\377\377\377\377\377\027" # Uses: 107
"\0050 \005\005" # Uses: 75
"\013\013\013\013\013\013\013\377\377\377\377" # Uses: 99
"%\005\005\005\005" # Uses: 99
"\377\377\237\377" # Uses: 83
",\000\000\000" # Uses: 70
"^t\321E\027]t\001" # Uses: 68
"\005\005\0050\377" # Uses: 77
"\000\000\000\000" # Uses: 74
"\005\005\007\005\005" # Uses: 73
"0 \005\005\005" # Uses: 68
"\000\006\000\000\000\000\000\000" # Uses: 81
"\200\000\000\000" # Uses: 84
"\001\002" # Uses: 75
"\000\000\000\177" # Uses: 56
"\000\005\005\005\223" # Uses: 52
"z\004\005\005\005" # Uses: 59
"\376\377\377\377\377\377\377\037" # Uses: 65
"E\005\005\005\000" # Uses: 62
"\\t\321E\027]t\001" # Uses: 58
"\005\005\0051" # Uses: 60
"\021\000\000\000" # Uses: 37
"\005\223" # Uses: 60
"\013\013\013\377\377\377\377\377\377\377\013" # Uses: 57
"\004\000\000\000" # Uses: 50
"\223\000\000\000=" # Uses: 37
"\005%\005\005\005" # Uses: 18
"\376\377\376\217" # Uses: 29
"\012\000" # Uses: 13
"\377\377\377\377\377\377\3777" # Uses: 9
"\024\224\024\024" # Uses: 2
###### End of recommended dictionary. ######
Done 1434245 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.LR9LjDwf6T corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.lXOaNEKSGf corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000x\366=" # Uses: 881
"\243\000\000\000" # Uses: 811
"\004UUUUUUU" # Uses: 749
"\327\000\000\000" # Uses: 812
"\033\000\000\000" # Uses: 786
"|\377\377\000" # Uses: 797
"\377\377\377\377\377\377\377\022" # Uses: 787
"\006\000\000\000\000\000\000\000" # Uses: 767
"\012\000\000\000\000\000\000\000" # Uses: 789
"\001\000\001\351" # Uses: 746
"\014\246" # Uses: 806
"\001\000\000\000\000\000\000x" # Uses: 742
"\370\000\000\000\000\000\000\000" # Uses: 703
"\374\034\035\000" # Uses: 722
"\261\000\000\000\000\000\000\000" # Uses: 712
"\001\000\015\314" # Uses: 661
"\001\000\000\000\000\000\000\004" # Uses: 639
"\023\220" # Uses: 675
"\001\007" # Uses: 713
"\001\000\000\022" # Uses: 696
"\001\000\000\000\000\000\000\002" # Uses: 660
"V\000\000\000" # Uses: 658
"\0055" # Uses: 618
"\323g\020\000" # Uses: 646
"4;\000\000" # Uses: 606
"\000\376\377\357" # Uses: 637
"\017\000\000\000\000\000\000\000" # Uses: 665
"\000\000\000\000" # Uses: 625
"\001\000\000\000\000\000\000\323" # Uses: 653
"\000\000\000\000\000\000\000\031" # Uses: 645
"\001.\377\017" # Uses: 635
"\305\277\300\000" # Uses: 638
"y\000\000\000\000\000\000\000" # Uses: 595
"\377\377\377\010" # Uses: 604
"\000\000\000\000\000\000\000\001" # Uses: 597
"\001\000\000\000\000\000\001n" # Uses: 570
"\377qc\242" # Uses: 596
"\337\000\000\000\000\000\000\000" # Uses: 535
"e\000\000\000" # Uses: 583
"\001\000\000\000\000\000\000\025" # Uses: 577
"\377\225" # Uses: 545
"\377\000\000\000\000\000\000\000" # Uses: 526
"\375\004x\000" # Uses: 496
"\000\000\000\000\000\000\000e" # Uses: 535
"\377~\377\373" # Uses: 496
"\273\377_\000" # Uses: 502
"\003\000\000\000\000\000\000\000" # Uses: 466
"\000\000\000\000\000\000\000\235" # Uses: 489
"\001\000\000\000\000\000\000=" # Uses: 496
"\351\007\000\000\000\000\000\000" # Uses: 476
"\273\000\000\000" # Uses: 477
"\000\243\242\323" # Uses: 443
"\000\000\000\000\000\000\000\020" # Uses: 449
"G\000\000\000\000\000\000\000" # Uses: 455
"\003\000" # Uses: 437
"\001\000\000\000\000\000\000\003" # Uses: 448
"\025\000\000\000\000\000\000\000" # Uses: 377
"\000\000\000\000\000\000\000\211" # Uses: 378
"\\\214\214\000" # Uses: 405
"\343\000\000\000\000\000\000\000" # Uses: 363
"\377\377\377\377" # Uses: 362
"{\000" # Uses: 360
"\012\000\000\000" # Uses: 348
"\242\377\377\000" # Uses: 308
"\227\376\001\000" # Uses: 306
"<\000\000\000\000\000\000\000" # Uses: 340
"A\000\000\000\000\000\000\000" # Uses: 303
"\375\375\377\000" # Uses: 220
" \000\000\000\000\000\000\000" # Uses: 269
"\000\000\000\000\000\000\000," # Uses: 240
"\001\000\000\000\000\000\000\014" # Uses: 227
".\377\377\000" # Uses: 175
"\011\000\000\000" # Uses: 153
"I\000\000\000\000\000\000\000" # Uses: 148
"\211\012\000\000\000\000\000\000" # Uses: 78
"\367\000" # Uses: 59
"\\\000\000\000\000\000\000\000" # Uses: 1
"\350\377,\000" # Uses: 0
###### End of recommended dictionary. ######
Done 1602570 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.lXOaNEKSGf corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.j5aCHLsjvU corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\303" # Uses: 534
"\001\000\000\000\000\000\000\020" # Uses: 558
"\212\000\000\000\000\000\000\000" # Uses: 519
"\000\000\000\000\000\000\000B" # Uses: 542
"\032\206" # Uses: 471
"\353\000\000\000" # Uses: 493
"\012\252\252\252\252\252\252\252" # Uses: 461
"\377." # Uses: 504
"\000\027" # Uses: 501
"\000\000\000\000\000\000\000\034" # Uses: 477
"\000\000\000\000\000\000\000H" # Uses: 432
"\036\272" # Uses: 442
"\377\006" # Uses: 480
"\017\000\000\000\000\000\000\000" # Uses: 461
"\001\000\000\000\000\000\000\032" # Uses: 425
"N\000\000\000" # Uses: 471
".\000\000\000\000\000\000\000" # Uses: 469
"\001\000\000]" # Uses: 397
"\011\000\000\000\000\000\000\000" # Uses: 431
"\314\000\000\000\000\000\000\000" # Uses: 430
"\252\252\252\252\252\252\252\012" # Uses: 458
"\006UUUUUUU" # Uses: 447
"\001\001\000\000\000\000\000\000" # Uses: 382
"\005\246" # Uses: 390
"\000\000\000\000\000\000\000(" # Uses: 394
"\377\377\377\377\377\377\377\003" # Uses: 385
"\000\000\000\000\000\000\000," # Uses: 370
"\020\010" # Uses: 347
"a\000\000\000\000\000\000\000" # Uses: 402
"\001\000\000\034" # Uses: 341
"\001\000\000\011" # Uses: 346
"\001\000\000\000\000\000\000X" # Uses: 369
"\377\377\377\377\377\377\377z" # Uses: 340
"\001\000\000\000\000\000\000\026" # Uses: 343
"\377\377\035\374" # Uses: 318
"f\000\000\000\000\000\000\000" # Uses: 319
"\000\000\000\000\000\000\000W" # Uses: 338
"\000\015" # Uses: 344
"\001\036" # Uses: 316
"\301\000\000\000\000\000\000\000" # Uses: 334
"\377\377\377@" # Uses: 317
"\016\000\000\000" # Uses: 265
"'\000\000\000\000\000\000\000" # Uses: 279
"\001\000\000\000\000\000\000\034" # Uses: 270
"\000\000\000\000\000\000\005a" # Uses: 273
"\011\000ot" # Uses: 227
"\000\000\000\000\000\000\000\001" # Uses: 251
"u\016" # Uses: 225
"\006\010\000\000" # Uses: 237
"\377\377\004\014" # Uses: 232
"\322\004\000\000\000\000\000\000" # Uses: 190
"\003\000\000\000" # Uses: 213
"\001\004" # Uses: 218
"\377\377\377\001" # Uses: 223
"\000\000\000\000\000\000\0022" # Uses: 204
"\001\000\017e" # Uses: 192
"x\017" # Uses: 164
"\0053" # Uses: 154
">\275" # Uses: 155
"\005UUUUUUU" # Uses: 143
"\000\001" # Uses: 121
"\333\031\000\000" # Uses: 148
"\377\377\377\031" # Uses: 124
"\377\377\377\377\377\377\0137" # Uses: 142
")\000\000\000\000\000\000\000" # Uses: 132
"\001\243" # Uses: 94
"\002\000\000\000\000\000\000\000" # Uses: 81
"\037\000\000\000" # Uses: 68
"\247\000" # Uses: 67
"\377\377\377\377\377\377\377\002" # Uses: 50
"\377\377\377\377\377\377\377\021" # Uses: 53
"\001\005" # Uses: 56
"\335\014\000\000" # Uses: 39
"\002\262" # Uses: 37
"\000\000\000\000\000\000\000." # Uses: 27
"\377\003" # Uses: 12
"\006\000" # Uses: 4
"\371\006\000\000" # Uses: 2
###### End of recommended dictionary. ######
Done 2846964 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.j5aCHLsjvU corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.Gn79ZKv7zI corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#13251821	REDUCE cov: 133 ft: 570 corp: 139/14074b lim: 4096 exec/s: 131206 rss: 43Mb L: 34/1708 MS: 1 EraseBytes-
#13295198	REDUCE cov: 133 ft: 570 corp: 139/14071b lim: 4096 exec/s: 131635 rss: 43Mb L: 349/1708 MS: 2 ChangeASCIIInt-EraseBytes-
#13316945	REDUCE cov: 133 ft: 570 corp: 139/14069b lim: 4096 exec/s: 130558 rss: 43Mb L: 69/1708 MS: 2 ChangeASCIIInt-EraseBytes-
#13528672	REDUCE cov: 133 ft: 570 corp: 139/14067b lim: 4096 exec/s: 131346 rss: 43Mb L: 136/1708 MS: 2 EraseBytes-CopyPart-
#13692115	REDUCE cov: 133 ft: 570 corp: 139/14066b lim: 4096 exec/s: 131654 rss: 43Mb L: 68/1708 MS: 3 CopyPart-CopyPart-EraseBytes-
#13800001	REDUCE cov: 133 ft: 570 corp: 139/14065b lim: 4096 exec/s: 131428 rss: 43Mb L: 56/1708 MS: 1 EraseBytes-
#14135552	REDUCE cov: 133 ft: 570 corp: 139/14060b lim: 4096 exec/s: 130884 rss: 43Mb L: 344/1708 MS: 1 EraseBytes-
#14269413	REDUCE cov: 133 ft: 570 corp: 139/14058b lim: 4096 exec/s: 130912 rss: 43Mb L: 71/1708 MS: 1 EraseBytes-
#14271025	REDUCE cov: 133 ft: 570 corp: 139/14029b lim: 4096 exec/s: 130926 rss: 43Mb L: 1679/1679 MS: 2 CopyPart-EraseBytes-
#14304271	REDUCE cov: 133 ft: 570 corp: 139/14028b lim: 4096 exec/s: 131231 rss: 43Mb L: 38/1679 MS: 1 EraseBytes-
#14342950	REDUCE cov: 133 ft: 570 corp: 139/14025b lim: 4096 exec/s: 131586 rss: 43Mb L: 1501/1679 MS: 4 InsertByte-EraseBytes-ChangeBit-CopyPart-
#14390841	REDUCE cov: 133 ft: 570 corp: 139/14023b lim: 4096 exec/s: 132026 rss: 43Mb L: 92/1679 MS: 1 EraseBytes-
#14636565	REDUCE cov: 133 ft: 570 corp: 139/14013b lim: 4096 exec/s: 131860 rss: 43Mb L: 818/1679 MS: 4 CrossOver-PersAutoDict-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\004"-"\031\000"-
#14923856	REDUCE cov: 133 ft: 570 corp: 139/14012b lim: 4096 exec/s: 132069 rss: 43Mb L: 70/1679 MS: 1 EraseBytes-
#15073052	REDUCE cov: 133 ft: 570 corp: 139/14011b lim: 4096 exec/s: 132219 rss: 43Mb L: 55/1679 MS: 1 EraseBytes-
#15126100	REDUCE cov: 133 ft: 571 corp: 140/14081b lim: 4096 exec/s: 131531 rss: 43Mb L: 70/1679 MS: 3 PersAutoDict-ChangeBinInt-CopyPart- DE: "?\000\000\000\000\000\000\000"-
#15154416	REDUCE cov: 133 ft: 571 corp: 140/14079b lim: 4096 exec/s: 131777 rss: 43Mb L: 260/1679 MS: 1 EraseBytes-
#15164304	REDUCE cov: 133 ft: 571 corp: 140/14063b lim: 4096 exec/s: 131863 rss: 43Mb L: 1485/1679 MS: 3 ChangeASCIIInt-ChangeByte-EraseBytes-
#15173108	REDUCE cov: 133 ft: 571 corp: 140/14061b lim: 4096 exec/s: 131940 rss: 43Mb L: 265/1679 MS: 4 EraseBytes-ChangeByte-ChangeASCIIInt-InsertRepeatedBytes-
#15183814	REDUCE cov: 133 ft: 571 corp: 140/14054b lim: 4096 exec/s: 132033 rss: 43Mb L: 1672/1672 MS: 1 EraseBytes-
#15193276	REDUCE cov: 133 ft: 571 corp: 140/14047b lim: 4096 exec/s: 132115 rss: 43Mb L: 195/1672 MS: 2 EraseBytes-CopyPart-
#15228777	REDUCE cov: 133 ft: 571 corp: 140/14045b lim: 4096 exec/s: 131282 rss: 43Mb L: 258/1672 MS: 1 EraseBytes-
#15462878	REDUCE cov: 133 ft: 571 corp: 140/14044b lim: 4096 exec/s: 132161 rss: 43Mb L: 1671/1671 MS: 1 EraseBytes-
#15496787	REDUCE cov: 133 ft: 571 corp: 140/14032b lim: 4096 exec/s: 131328 rss: 43Mb L: 58/1671 MS: 4 CopyPart-ChangeASCIIInt-ChangeBit-EraseBytes-
#15499683	REDUCE cov: 133 ft: 571 corp: 140/14030b lim: 4096 exec/s: 131353 rss: 43Mb L: 206/1671 MS: 1 EraseBytes-
#15558840	REDUCE cov: 133 ft: 571 corp: 140/14029b lim: 4096 exec/s: 131854 rss: 43Mb L: 1484/1671 MS: 2 ShuffleBytes-EraseBytes-
#15597114	REDUCE cov: 133 ft: 571 corp: 140/14018b lim: 4096 exec/s: 132178 rss: 43Mb L: 1473/1671 MS: 4 ChangeASCIIInt-CopyPart-ChangeByte-EraseBytes-
#15650865	REDUCE cov: 133 ft: 571 corp: 140/14017b lim: 4096 exec/s: 131519 rss: 43Mb L: 296/1671 MS: 1 EraseBytes-
#15855255	REDUCE cov: 133 ft: 571 corp: 140/14016b lim: 4096 exec/s: 132127 rss: 43Mb L: 343/1671 MS: 5 ChangeASCIIInt-InsertByte-EraseBytes-ShuffleBytes-CopyPart-
#15898351	REDUCE cov: 133 ft: 571 corp: 140/14015b lim: 4096 exec/s: 132486 rss: 43Mb L: 78/1671 MS: 1 EraseBytes-
#15899842	REDUCE cov: 133 ft: 571 corp: 140/14014b lim: 4096 exec/s: 132498 rss: 43Mb L: 54/1671 MS: 1 EraseBytes-
#15902217	DONE   cov: 133 ft: 571 corp: 140/14014b lim: 4096 exec/s: 131423 rss: 43Mb
###### Recommended dictionary. ######
"\002\000\000\000\000\000\000\000" # Uses: 37112
"\003\000\000\000\000\000\000\000" # Uses: 36924
"\001\000\000\000" # Uses: 38855
"\016\000" # Uses: 38961
"\001\000\000\000\000\000\000\025" # Uses: 36774
"\000\000\000\000\000\000\000\025" # Uses: 36867
"\377\377\377\377\377\377\377\003" # Uses: 36618
"\377\377\376\277" # Uses: 38457
"\000\000\000\000\000\000\000\004" # Uses: 36464
"\000\000\000\000" # Uses: 38194
"\000\012" # Uses: 38762
"\030\000" # Uses: 38093
"\014\000" # Uses: 38419
"-\000\000\000\000\000\000\000" # Uses: 36000
"\377\377\377\377\377\377\377\377" # Uses: 35798
"\377\005" # Uses: 37938
"?\000\000\000\000\000\000\000" # Uses: 35684
"\024\214\000\000\000\000\000\000" # Uses: 35373
"\001\000\000\000\000\000\0032" # Uses: 35194
"\225\003\000\000\000\000\000\000" # Uses: 35444
"\377\004" # Uses: 37611
"\000\035" # Uses: 36962
"\031\000" # Uses: 37128
"<\000" # Uses: 37227
"\032\000\000\000" # Uses: 36781
"\000\000\000\000\000\000\000\001" # Uses: 34863
"\001P" # Uses: 36661
"\031\000\000\000\000\000\000\000" # Uses: 34951
"\001\000\000\000\000\000\000\000" # Uses: 33974
"\000\000\000\000\000\000\000\000" # Uses: 34320
"\015\000" # Uses: 36091
"i\000\000\000\000\000\000\000" # Uses: 31103
"\000\003" # Uses: 29396
"\000\000\000\000\000\000\000\010" # Uses: 27225
"\000\000\000\031" # Uses: 27770
"\000\033" # Uses: 26054
"\377\377" # Uses: 22513
"\377\377\377\377\377\377\377\325" # Uses: 17766
"\007\377\377\377\377\377\377\377" # Uses: 16870
"\001\000\000\000\000\000\001I" # Uses: 14501
"\377\022" # Uses: 12572
"\001\004" # Uses: 10340
"\370\377\377\377\377\377\377\177" # Uses: 9269
"\004\000\000\000" # Uses: 6007
"\000\000\000\000\000\000\000\016" # Uses: 5573
###### End of recommended dictionary. ######
Done 15902217 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.Gn79ZKv7zI corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.ndMhSGlJ0f corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"\001n\263\344S\006\353>" # Uses: 371
"\263\003\216\203" # Uses: 340
"trehunkeel" # Uses: 325
"transf" # Uses: 365
"UUUUUUU\005" # Uses: 331
"\220\377\377\377" # Uses: 313
"\261\317S\325" # Uses: 340
"oyn^" # Uses: 336
"\377\007" # Uses: 299
".proxy-+uthentica" # Uses: 302
"\377\377\377\377\377\377\377\000" # Uses: 310
"\001\000\000\012" # Uses: 294
"con" # Uses: 310
"oxy9-myreco" # Uses: 300
"proxy-aut`e" # Uses: 286
"upoxy" # Uses: 284
"\377\377\377\377\377\377\377\021" # Uses: 306
"con4lt-eenngvh" # Uses: 321
"\001\000\000\000\000\000\307\360" # Uses: 316
"\377\177" # Uses: 267
"\376\377\377\201" # Uses: 318
"\010\000" # Uses: 261
"~con" # Uses: 254
"\377\377\377\377\377\377\377\013" # Uses: 285
"\377\377\377\377\377\377\377\001" # Uses: 273
"\377\377\377\375" # Uses: 265
"\377\016" # Uses: 264
"upox" # Uses: 251
"engthal" # Uses: 273
"\364\357p\203" # Uses: 269
"tcooki" # Uses: 266
"\377\377\377\034" # Uses: 253
"conten|-" # Uses: 243
"\377\377\377\377\377\377\377\007" # Uses: 206
"xproxy-authentico" # Uses: 219
"\000\000\001\227" # Uses: 235
"\377\377\377\377\377\377\377\033" # Uses: 216
"up2" # Uses: 234
"set-ocokie" # Uses: 208
"bset" # Uses: 205
"proxy-authentica" # Uses: 200
"5~con" # Uses: 170
"\377\377\377\201" # Uses: 201
"cmntent-le" # Uses: 173
"\000\000\000\000\000\000\000\027" # Uses: 171
"content-le" # Uses: 169
"\377\377\377\002" # Uses: 201
"content" # Uses: 153
"proxy-autwhenticat" # Uses: 166
"co" # Uses: 180
"\001\000\000\004" # Uses: 150
"\000\000\000\025" # Uses: 143
"eng" # Uses: 155
"\377\377\377\377\377\377\377\214" # Uses: 139
"\377\020" # Uses: 150
"\000\000\000\000\000\000\000\013" # Uses: 137
"c2" # Uses: 121
"U\000\000\000\000\000\000\000" # Uses: 124
"ckntent-le" # Uses: 132
"proxy9" # Uses: 114
"\003\000\000\000" # Uses: 123
"\007\000\000\000\000\000\000\000" # Uses: 114
"trans*er-encoding" # Uses: 111
"1engt" # Uses: 113
"eicate" # Uses: 100
"\377\377\377\005" # Uses: 97
"enngth" # Uses: 86
"\375\377\377\377\377\377\377\377" # Uses: 101
"enh" # Uses: 82
"\001\000\000\000\000\000\000\004" # Uses: 80
"con^" # Uses: 81
"\001\000\000\000\000\000\000\023" # Uses: 63
"c$$$" # Uses: 64
"en$$$" # Uses: 34
"\221\377\377\377" # Uses: 19
"xp" # Uses: 14
"\010\000\000\000\000\000\000\000" # Uses: 12
"~co" # Uses: 4
###### End of recommended dictionary. ######
Done 1172045 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.ndMhSGlJ0f corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.npa38HgFZy corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"1Co*nt" # Uses: 1028
"\012\000\000\000" # Uses: 1025
"\002\000\000\000" # Uses: 1074
"o n: httion:" # Uses: 1021
"3\001\000\000" # Uses: 991
"\377\377\377\377\377\377\377\003" # Uses: 952
"1Cmnt" # Uses: 1012
"\000\000\001-" # Uses: 917
"/foobarr?key=n:" # Uses: 928
"2Co" # Uses: 870
"1C/nt" # Uses: 887
"http://foo/bar?key=\344\366\374" # Uses: 840
"5aJN" # Uses: 807
"5\001\000\000" # Uses: 792
"\001\000\000\000\000\000\000$" # Uses: 812
"\377\377\377\377\377\377\377+" # Uses: 730
"\377\377i\003n:" # Uses: 787
"\377\001:\011 2" # Uses: 771
"\377\377\012\271" # Uses: 758
"\022\322" # Uses: 730
"=\000\000\000\000\000\000\000" # Uses: 708
"\377\377\377\377\377\377\377-" # Uses: 710
"\331\012\000\000" # Uses: 680
"\037\000\000\000\000\000\000\000" # Uses: 664
"\366n:" # Uses: 708
"\377\377\002\220" # Uses: 657
"01\031M:" # Uses: 629
"\377\213\225\372" # Uses: 618
"\377\000\000\000\000\000\000\000" # Uses: 602
"pr%1ivate" # Uses: 589
"private" # Uses: 582
"\374\366" # Uses: 569
"\0024" # Uses: 599
"\344\366\374" # Uses: 570
"\021$" # Uses: 528
"0Co" # Uses: 551
"2=\"a,b\"" # Uses: 557
"\0142Co" # Uses: 515
"\3622" # Uses: 514
"3Cont" # Uses: 505
"2C" # Uses: 530
"&\274\206\252" # Uses: 496
"\3561" # Uses: 472
"ot" # Uses: 484
"\273\374\015\000" # Uses: 490
"\020#5\352\225\270\377\377oved" # Uses: 491
"\377\377\377\024" # Uses: 482
"- 011" # Uses: 455
"-01" # Uses: 431
"\377\377\377\377\377\377\377\024" # Uses: 443
"\022$\000\000" # Uses: 415
"\003\000\000\000" # Uses: 382
"0Cn-" # Uses: 395
"0Cn-\302" # Uses: 384
"\213ve\220" # Uses: 316
"\366;" # Uses: 357
"\377\377\377\377\377\377\377\037" # Uses: 288
"\377\377\377Y" # Uses: 318
"01 M1" # Uses: 271
"\267\225\3526" # Uses: 264
"-0XxHLo\335" # Uses: 249
"-001\0131\013" # Uses: 258
"\370\374" # Uses: 246
"\320\316\337\262:" # Uses: 230
"\377\014\353\331" # Uses: 243
"TTHP" # Uses: 206
"\213ved" # Uses: 171
"01 M:" # Uses: 187
"Xw^a" # Uses: 247
"-04HTT\374" # Uses: 170
"\377z\377\377\377\377\377\377\377\363\377\377\377\377\377\241\241\241\241\241\241\241\241\241\241\241\241\24101 Mov\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241\241" # Uses: 130
"\377\377\377\035" # Uses: 154
"\014\014\014\014\014\014\011\014\014\014\014\014\011\014pr=ec" # Uses: 90
"81 M:" # Uses: 95
"\377\001h: 3" # Uses: 86
"O\000\000\000\000\000\000\000" # Uses: 78
"01 z:" # Uses: 74
"\000\000\000\002" # Uses: 26
###### End of recommended dictionary. ######
Done 2863092 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.npa38HgFZy corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.JgeTtw1LrO corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"Q\000\000\000\000\000\000\000" # Uses: 1268
"p-a" # Uses: 1241
": 1" # Uses: 1288
"\023\000\000\000\000\000\000\000" # Uses: 1213
"\377\377\032\274" # Uses: 1211
"\000\000\000\000\000\000\001\000" # Uses: 1181
"ked" # Uses: 1212
"OKa" # Uses: 1261
"\232\003" # Uses: 1108
"\244F\306\017" # Uses: 1147
"\353\246K\244" # Uses: 1159
"\033\265\213\212" # Uses: 1108
"-Heep-a" # Uses: 1082
"\377\006" # Uses: 1018
"\001\000" # Uses: 1001
"\215\235k\004" # Uses: 971
"\215\376\377\377" # Uses: 1027
"\002\000\000\000" # Uses: 959
"\010\000\000\000" # Uses: 963
"\377\377\376\233" # Uses: 922
"\377\377\377\010" # Uses: 1026
"\234\376\377\377" # Uses: 958
")(\315+" # Uses: 924
"+1" # Uses: 893
"\016\000\000\000\000\000\000\000" # Uses: 873
"\376\377\376\216" # Uses: 812
"t\361_h" # Uses: 864
"\024\327T\316" # Uses: 814
"\377\377\377\377\377\377\017\000" # Uses: 773
"\377\377\377\377\377\377\002c" # Uses: 767
"\316\231\270\257" # Uses: 857
"\3171>\360" # Uses: 740
"\374\006z\027" # Uses: 721
"\001\000\000\004" # Uses: 760
"4HTTP/nection: keep-l\023v00 OK>" # Uses: 636
"\377\377\377\377\377\377\377%" # Uses: 661
"\313\237\327r" # Uses: 674
"\000\000\000\005" # Uses: 637
"\016\306F\245" # Uses: 632
"\033\000\000\000\000\000\000\000" # Uses: 649
"\377\377\377\377\377\377\377\231" # Uses: 656
"\377\377\377\377\377\377\002\336" # Uses: 615
"4G1s" # Uses: 589
"\003\000\000\000\000\000\000\000" # Uses: 633
"\011\000\000\000\000\000\000\000" # Uses: 459
"\014\363gO" # Uses: 498
"\022\000\000\000\000\000\000\000" # Uses: 401
"\000\000\000\000\000\000\000J" # Uses: 434
"\311\237\327r" # Uses: 441
"\377\377\377\377\377\377\377]" # Uses: 428
"\352\003\317\"" # Uses: 453
"2*" # Uses: 418
"\"\353\" \377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377" # Uses: 383
"\221\201R\214" # Uses: 387
"\224\001\000\000\000\000\000\000" # Uses: 401
"Uz)h" # Uses: 364
"\377\377\377\002" # Uses: 392
"\377\377\377\003" # Uses: 355
"\004UUUUUUU" # Uses: 322
"1\017" # Uses: 330
"\314$\221\242" # Uses: 315
"\376\377\377\377\377\377\377\177" # Uses: 372
"\001\000\000\000\000\000\000\015" # Uses: 286
"\254_ r" # Uses: 294
"\006UUUUUUU" # Uses: 277
"\214%W\021" # Uses: 293
"\213\333\243#" # Uses: 276
"\377\000" # Uses: 241
"5Fz\237" # Uses: 177
"ding:un" # Uses: 174
"\001\000\000\000\000\000\002\355" # Uses: 144
"\031\000\000\000" # Uses: 136
"\007\000\000\000\000\000\000\000" # Uses: 119
"\3475}o" # Uses: 65
"\022\364\300\323" # Uses: 62
"\203\000\000\000\000\000\000\000" # Uses: 60
"\016~\007\000\000\000\000\000" # Uses: 32
"122000000000% 2" # Uses: 36
###### End of recommended dictionary. ######
Done 1735282 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.JgeTtw1LrO corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.MF4UhTWtnp corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
#47655974	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 403864 rss: 43Mb L: 32/407 MS: 5 ChangeBinInt-ShuffleBytes-CopyPart-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\203d"-
#47795021	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 405042 rss: 43Mb L: 385/407 MS: 2 EraseBytes-CrossOver-
#47910188	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 406018 rss: 43Mb L: 31/407 MS: 2 ShuffleBytes-EraseBytes-
#48002420	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 403381 rss: 43Mb L: 150/407 MS: 2 ChangeBit-EraseBytes-
#48025631	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 403576 rss: 43Mb L: 45/407 MS: 1 EraseBytes-
#48080024	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 404033 rss: 43Mb L: 45/407 MS: 3 ChangeBit-PersAutoDict-EraseBytes- DE: "\373\377\377\377"-
#48194807	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 404998 rss: 43Mb L: 66/407 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#48214278	REDUCE cov: 348 ft: 1206 corp: 326/19Kb lim: 4096 exec/s: 405162 rss: 43Mb L: 181/407 MS: 1 EraseBytes-
#48523699	NEW    cov: 349 ft: 1207 corp: 327/19Kb lim: 4096 exec/s: 404364 rss: 43Mb L: 34/407 MS: 1 CrossOver-
#48826065	REDUCE cov: 349 ft: 1210 corp: 328/20Kb lim: 4096 exec/s: 406883 rss: 43Mb L: 273/407 MS: 1 CopyPart-
#48844086	REDUCE cov: 349 ft: 1210 corp: 328/20Kb lim: 4096 exec/s: 407034 rss: 43Mb L: 200/407 MS: 1 EraseBytes-
#48879266	DONE   cov: 349 ft: 1210 corp: 328/20Kb lim: 4096 exec/s: 403960 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\010" # Uses: 73450
"\000\000\000\000\000\000\203d" # Uses: 73595
"\377\377" # Uses: 74441
"\001\000" # Uses: 74775
"\377\377\377\377" # Uses: 73951
"\000\000\000\000" # Uses: 74718
"\017\000\000\000\000\000\000\000" # Uses: 74082
"c\000\000\000\000\000\000\000" # Uses: 73744
"\000\000" # Uses: 74311
"\002\000\000\000\000\000\000\000" # Uses: 73164
"\010\000\000\000\000\000\000\000" # Uses: 74207
"w\000\000\000\000\000\000\000" # Uses: 73829
"\377\377\377\377\377\377\377K" # Uses: 73526
"\376\377\377\377\377\377\377\377" # Uses: 73828
"\001\000\000\000\000\000\000\003" # Uses: 73771
"\000\000\000\000\000\000\000\000" # Uses: 73515
"\000\000\000\000\000\000\000\010" # Uses: 73507
"\377\377\377\377\377\377\377S" # Uses: 73699
"\001\000\000\000" # Uses: 74336
"\217\000\000\000\000\000\000\000" # Uses: 73848
"\377\377\377\377\377\377\377\016" # Uses: 73678
"\000\000\000\000\000\000\000\002" # Uses: 73294
"\012\000\000\000\000\000\000\000" # Uses: 73829
"\001\000\000\000\000\000\000\000" # Uses: 73107
"\002\000\000\000" # Uses: 73801
"u\000\000\000\000\000\000\000" # Uses: 72371
"\000\000\000\000\000\000\000\011" # Uses: 72327
"chromium.o$g" # Uses: 69391
"\001\000\000\000\000\000\000\007" # Uses: 72122
"\376\377\377\377" # Uses: 72492
"\370\377\377\377" # Uses: 72527
"chromium.org" # Uses: 69341
"\000\000\000\000mium.org" # Uses: 68989
"\377\377\377\371" # Uses: 71830
"n\000" # Uses: 71513
"\352\377\377\377" # Uses: 71224
"\011\000\000\000\000\000\000\000" # Uses: 70501
"i'\000\000\000\000\000\000" # Uses: 70415
"b\000\000\000" # Uses: 71680
"\000\000\000\000\000\000\000P" # Uses: 70742
"\036\000\000\000\000\000\000\000" # Uses: 70601
"\005\000\000\000\000\000\000\000" # Uses: 70332
"\001\000\000\000\000\000\000\001" # Uses: 70184
"\003\000\000\000\000\000\000\000" # Uses: 69816
"chromiu\206.org" # Uses: 66639
"\373\377\377\377" # Uses: 69485
"\374\377\377\377" # Uses: 69426
"\000\000\000\306" # Uses: 68405
"\377\377\377\377\377\377\003\342" # Uses: 67912
"\001\000\000\012" # Uses: 68658
"\021\000\000\000\000\000\000\000" # Uses: 67721
"\024\000\000\000\000\000\000\000" # Uses: 67001
"\001\000\000\000\000\000\000\002" # Uses: 66269
"`\000\000\000\000\000\000\000" # Uses: 66178
"\000\000\000\000\000\000\000\210" # Uses: 65443
"\007\000\000\000" # Uses: 66184
"chromiut.org" # Uses: 62030
"\377\377\377\377\377\377\377\001" # Uses: 64441
"\010\000" # Uses: 62838
"\000\000\000u" # Uses: 62287
"\000\000\000\372" # Uses: 55394
"\000\000\000n" # Uses: 41927
"\021\000\000\000" # Uses: 40523
"\000\000\000K" # Uses: 23708
"\000G" # Uses: 2253
###### End of recommended dictionary. ######
Done 48879266 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.MF4UhTWtnp corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.Zvf3dh4jFO corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\016" # Uses: 1422
"\006\000\000\000" # Uses: 1595
"NoAtftotAf" # Uses: 1387
"\324\000\000\000\000\000\000\000" # Uses: 1472
"NoAtdt" # Uses: 1499
"\377\000\000\000" # Uses: 1535
" \000\000\000\000\000\000\000" # Uses: 1461
"\377\005" # Uses: 1516
"Bt'T" # Uses: 1491
"Versio" # Uses: 1501
"NotAfte" # Uses: 1458
"NNoArsion" # Uses: 1310
"No'After" # Uses: 1498
"\021\000" # Uses: 1498
"\032\000\000\000" # Uses: 1421
"\377\377\377\3772\272-\261" # Uses: 1386
"NotAqueoce" # Uses: 1273
"NSequence" # Uses: 1325
"NoAtfte" # Uses: 1428
"\014\314\314\313" # Uses: 1363
"\013\000" # Uses: 1370
"\377\377\377\375" # Uses: 1347
"C\000\000\000\000\000\000\000" # Uses: 1236
"Ve" # Uses: 1323
"\001\000\000\000\000\000\000I" # Uses: 1269
"NoArsion" # Uses: 1238
"NotAfter [0, Seq" # Uses: 1192
"Seqnullu" # Uses: 1222
"NotAfBsi" # Uses: 1244
"\377\377\002\254" # Uses: 1327
"NotAque" # Uses: 1202
"\314\314\314\014" # Uses: 1265
"e\000\000\000" # Uses: 1221
"\254\000\000\000\000\000\000\000" # Uses: 1140
"Sequcene" # Uses: 1059
"\377\377\377\377\377\377\377\002" # Uses: 1115
"NotA[[" # Uses: 1089
"\377\377\377\012" # Uses: 1192
"Type" # Uses: 1064
"BlockeVedterSequence" # Uses: 866
"Versi" # Uses: 1127
"\377\377\377\377\377\377\377\022" # Uses: 995
"\001\000\000\000" # Uses: 1009
"\000\000\377p" # Uses: 1026
"\374\377\377\377" # Uses: 1063
"\327\377\377\377" # Uses: 951
"\000\000\000\010" # Uses: 1053
"BlockeVer" # Uses: 896
"\377\001" # Uses: 970
"NotAfterSequeoce" # Uses: 838
"\377\377\377\3772\260\336~" # Uses: 919
"NSequen/" # Uses: 825
"\001\000\000s" # Uses: 898
"\010\000\000\000" # Uses: 870
"\377\377\020\032" # Uses: 868
"NotA" # Uses: 834
"Spe" # Uses: 831
"\377\377\377\377\377\377\377\215" # Uses: 675
"\000\000\000\365" # Uses: 724
"\000\003" # Uses: 689
"NSequete" # Uses: 609
"BtTyfooooooo" # Uses: 571
"\001\000\000\000\000\000\0004" # Uses: 526
"6oAtdter" # Uses: 411
"\377\377\377\377\377\377\377+" # Uses: 397
"BlockeViorn" # Uses: 341
"\377\377\377\377\377\377\377\013" # Uses: 341
"Typt" # Uses: 394
"BlockeVedterS" # Uses: 321
"NSeVersion" # Uses: 321
"BnumberS" # Uses: 326
"\177\002\000\000" # Uses: 333
"x\000\000\000" # Uses: 334
"\001\000\000*" # Uses: 309
"\006\375\200G" # Uses: 315
"V5555555" # Uses: 223
"\377\377\377\014" # Uses: 184
"\377$" # Uses: 199
###### End of recommended dictionary. ######
Done 4639562 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.Zvf3dh4jFO corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.GTAWt22c8m corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#266686	REDUCE cov: 187 ft: 586 corp: 91/26Kb lim: 3370 exec/s: 38098 rss: 42Mb L: 96/1600 MS: 3 EraseBytes-ChangeByte-InsertByte-
#267890	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3381 exec/s: 38270 rss: 42Mb L: 172/1600 MS: 4 CopyPart-EraseBytes-InsertRepeatedBytes-ChangeBinInt-
#268764	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3381 exec/s: 38394 rss: 42Mb L: 128/1600 MS: 4 ShuffleBytes-CopyPart-CrossOver-EraseBytes-
#269067	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3381 exec/s: 38438 rss: 42Mb L: 109/1600 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#269559	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3381 exec/s: 38508 rss: 42Mb L: 99/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\000"-
#282445	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3502 exec/s: 40349 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#287974	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3557 exec/s: 35996 rss: 42Mb L: 96/1600 MS: 4 InsertByte-ShuffleBytes-CopyPart-EraseBytes-
#291022	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3579 exec/s: 36377 rss: 42Mb L: 98/1600 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#293903	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3601 exec/s: 36737 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#297607	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3634 exec/s: 37200 rss: 42Mb L: 613/1600 MS: 4 InsertByte-InsertByte-ChangeByte-EraseBytes-
#312703	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3777 exec/s: 39087 rss: 42Mb L: 97/1600 MS: 1 EraseBytes-
#330804	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 3953 exec/s: 36756 rss: 42Mb L: 576/1600 MS: 1 EraseBytes-
#343855	REDUCE cov: 187 ft: 587 corp: 92/26Kb lim: 4074 exec/s: 38206 rss: 42Mb L: 193/1600 MS: 1 EraseBytes-
#392326	REDUCE cov: 187 ft: 588 corp: 93/26Kb lim: 4096 exec/s: 39232 rss: 42Mb L: 96/1600 MS: 1 PersAutoDict- DE: "\000\000\000\000\000\000\000\001"-
#400548	REDUCE cov: 187 ft: 588 corp: 93/26Kb lim: 4096 exec/s: 36413 rss: 42Mb L: 353/1600 MS: 2 InsertRepeatedBytes-EraseBytes-
#524288	pulse  cov: 187 ft: 588 corp: 93/26Kb lim: 4096 exec/s: 37449 rss: 42Mb
#554783	REDUCE cov: 187 ft: 588 corp: 93/26Kb lim: 4096 exec/s: 39627 rss: 42Mb L: 96/1600 MS: 5 EraseBytes-ChangeBinInt-ChangeBinInt-ChangeASCIIInt-InsertByte-
#663994	REDUCE cov: 187 ft: 589 corp: 94/26Kb lim: 4096 exec/s: 39058 rss: 42Mb L: 96/1600 MS: 1 ChangeBit-
#782286	REDUCE cov: 187 ft: 589 corp: 94/26Kb lim: 4096 exec/s: 39114 rss: 42Mb L: 96/1600 MS: 2 ChangeBit-EraseBytes-
#889806	REDUCE cov: 187 ft: 589 corp: 94/26Kb lim: 4096 exec/s: 38687 rss: 42Mb L: 333/1600 MS: 5 InsertByte-ChangeBinInt-PersAutoDict-CopyPart-EraseBytes- DE: "\377\377"-
#918110	REDUCE cov: 187 ft: 589 corp: 94/26Kb lim: 4096 exec/s: 38254 rss: 42Mb L: 160/1600 MS: 4 ChangeBit-EraseBytes-PersAutoDict-InsertByte- DE: "\000\000\000\001"-
#965277	REDUCE cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 38611 rss: 42Mb L: 97/1600 MS: 2 InsertByte-ChangeByte-
#969711	REDUCE cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 37296 rss: 42Mb L: 96/1600 MS: 4 CrossOver-InsertRepeatedBytes-InsertRepeatedBytes-CrossOver-
#1037020	REDUCE cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 37036 rss: 42Mb L: 289/1600 MS: 4 EraseBytes-ChangeASCIIInt-CrossOver-InsertRepeatedBytes-
#1048576	pulse  cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 37449 rss: 42Mb
#1056735	REDUCE cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 37740 rss: 42Mb L: 608/1600 MS: 5 ShuffleBytes-ChangeByte-PersAutoDict-ShuffleBytes-EraseBytes- DE: "\006\000\000\000\000\000\000\000"-
#1192640	REDUCE cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 37270 rss: 42Mb L: 147/1600 MS: 5 InsertByte-CopyPart-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#1196641	REDUCE cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 37395 rss: 42Mb L: 139/1600 MS: 1 EraseBytes-
#1211368	REDUCE cov: 187 ft: 590 corp: 95/26Kb lim: 4096 exec/s: 36708 rss: 42Mb L: 134/1600 MS: 2 CopyPart-EraseBytes-
#1212765	REDUCE cov: 187 ft: 590 corp: 95/25Kb lim: 4096 exec/s: 36750 rss: 42Mb L: 97/1600 MS: 2 ChangeBinInt-EraseBytes-
#1229583	REDUCE cov: 187 ft: 590 corp: 95/25Kb lim: 4096 exec/s: 37260 rss: 42Mb L: 96/1600 MS: 3 ChangeBinInt-ChangeASCIIInt-EraseBytes-
#1349212	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 36465 rss: 42Mb L: 224/1600 MS: 4 ShuffleBytes-CrossOver-InsertRepeatedBytes-InsertRepeatedBytes-
#1700964	NEW    cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 34713 rss: 42Mb L: 96/1600 MS: 2 ChangeByte-ShuffleBytes-
#2097152	pulse  cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 33825 rss: 42Mb
#2568436	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 32928 rss: 42Mb L: 288/1600 MS: 2 ChangeByte-EraseBytes-
#2616506	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 32706 rss: 42Mb L: 96/1600 MS: 5 ShuffleBytes-ShuffleBytes-ChangeBit-CopyPart-EraseBytes-
#2842490	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 32672 rss: 42Mb L: 129/1600 MS: 4 ChangeBit-InsertByte-InsertRepeatedBytes-EraseBytes-
#3145033	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 32092 rss: 42Mb L: 128/1600 MS: 3 InsertByte-EraseBytes-InsertByte-
#3620947	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 32043 rss: 42Mb L: 332/1600 MS: 4 CMP-CopyPart-InsertByte-EraseBytes- DE: "\001\000\000\027"-
#3621705	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 32050 rss: 42Mb L: 244/1600 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#3630199	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 31843 rss: 42Mb L: 228/1600 MS: 4 CrossOver-EraseBytes-ChangeBit-InsertRepeatedBytes-
#3656416	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 32073 rss: 42Mb L: 227/1600 MS: 2 EraseBytes-CrossOver-
#3710030	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 31983 rss: 42Mb L: 224/1600 MS: 4 ShuffleBytes-EraseBytes-CMP-PersAutoDict- DE: "\373\377\377\377"-"\377\377\377\377"-
#3842045	DONE   cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 31752 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\001\372" # Uses: 11528
"\377\377\377\377\377\377\377\016" # Uses: 11394
"\001\000" # Uses: 11416
"\000\000\000\000" # Uses: 11742
"\377\377\377\377\377\377\377\003" # Uses: 11143
"\000\000\177\377\377\200\007\377" # Uses: 11299
"\010\000\000\000\000\000\000\000" # Uses: 11365
"i\374\000\000\000\000\000\000" # Uses: 11273
"\001\000*\177Q\374'q" # Uses: 11382
"\001\000\000\000\000\000\000\004" # Uses: 11373
"\000\000" # Uses: 11439
"\010\377\377\377\377\377\377\377" # Uses: 11289
"\377\377\377\377" # Uses: 11132
"\000\000\000\001" # Uses: 11321
"\007\000\000\000\000\000\000\000" # Uses: 11243
"\002\000" # Uses: 11296
"\377\377\377\377\377\377\377\377" # Uses: 11314
"\000\000\000\000\000\000\000\001" # Uses: 11238
"\006\000\000\000\000\000\000\000" # Uses: 11256
"\027\000" # Uses: 11253
"\003\000" # Uses: 11295
"\377\377" # Uses: 11125
"\020\000" # Uses: 11167
"\377\377\377\377\377\377\377\021" # Uses: 11160
" \000\000\000\000\000\000\000" # Uses: 11009
"\376\377\377\377" # Uses: 11048
"\001\000\000\000" # Uses: 11142
"\000\000\000\000\000\000\000\002" # Uses: 10950
"\000\000\000\370" # Uses: 10925
"\001\000\000\000\000\000\0007" # Uses: 11123
"\012\000\000\000\000\000\000\000" # Uses: 10510
"\001\000\000\027" # Uses: 622
"\373\377\377\377" # Uses: 329
###### End of recommended dictionary. ######
Done 3842045 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.GTAWt22c8m corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.uCW4WJeztp corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#5435276	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47677 rss: 42Mb L: 1965/3319 MS: 2 EraseBytes-CopyPart-
#5440167	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47720 rss: 42Mb L: 49/3319 MS: 1 EraseBytes-
#5447895	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47788 rss: 42Mb L: 32/3319 MS: 3 ChangeASCIIInt-CopyPart-EraseBytes-
#5451016	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47815 rss: 42Mb L: 145/3319 MS: 1 EraseBytes-
#5469662	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47562 rss: 42Mb L: 1961/3319 MS: 1 EraseBytes-
#5476658	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47623 rss: 42Mb L: 66/3319 MS: 1 EraseBytes-
#5509210	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47493 rss: 42Mb L: 346/3319 MS: 2 ShuffleBytes-EraseBytes-
#5518101	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47569 rss: 42Mb L: 199/3319 MS: 1 EraseBytes-
#5547262	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47821 rss: 42Mb L: 48/3319 MS: 1 EraseBytes-
#5556781	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47493 rss: 42Mb L: 1246/3319 MS: 4 CopyPart-ChangeASCIIInt-ShuffleBytes-EraseBytes-
#5569952	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47606 rss: 42Mb L: 170/3319 MS: 1 EraseBytes-
#5572360	REDUCE cov: 428 ft: 735 corp: 149/23Kb lim: 4096 exec/s: 47627 rss: 42Mb L: 1893/3319 MS: 3 EraseBytes-CopyPart-CopyPart-
#5583650	REDUCE cov: 428 ft: 736 corp: 150/25Kb lim: 4096 exec/s: 47723 rss: 42Mb L: 2350/3319 MS: 5 CopyPart-CrossOver-CopyPart-ChangeBinInt-CopyPart-
#5603416	REDUCE cov: 428 ft: 736 corp: 150/25Kb lim: 4096 exec/s: 47486 rss: 42Mb L: 118/3319 MS: 1 EraseBytes-
#5604584	REDUCE cov: 428 ft: 736 corp: 150/25Kb lim: 4096 exec/s: 47496 rss: 42Mb L: 1879/3319 MS: 3 ChangeBit-InsertByte-EraseBytes-
#5609348	REDUCE cov: 428 ft: 736 corp: 150/25Kb lim: 4096 exec/s: 47536 rss: 42Mb L: 1939/3319 MS: 4 ChangeASCIIInt-ChangeBinInt-ShuffleBytes-EraseBytes-
#5611772	REDUCE cov: 428 ft: 736 corp: 150/25Kb lim: 4096 exec/s: 47557 rss: 42Mb L: 1819/3319 MS: 4 ChangeByte-ChangeBit-ChangeByte-EraseBytes-
#5611990	REDUCE cov: 428 ft: 736 corp: 150/24Kb lim: 4096 exec/s: 47559 rss: 42Mb L: 1937/3319 MS: 3 CopyPart-InsertByte-EraseBytes-
#5631391	REDUCE cov: 428 ft: 736 corp: 150/24Kb lim: 4096 exec/s: 47723 rss: 42Mb L: 1613/3319 MS: 1 EraseBytes-
#5663408	REDUCE cov: 428 ft: 736 corp: 150/24Kb lim: 4096 exec/s: 47591 rss: 42Mb L: 143/3319 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377"-
#5675718	REDUCE cov: 428 ft: 737 corp: 151/27Kb lim: 4096 exec/s: 47695 rss: 42Mb L: 2291/3319 MS: 5 ChangeBit-CopyPart-CopyPart-ChangeBit-CopyPart-
#5678045	REDUCE cov: 428 ft: 737 corp: 151/26Kb lim: 4096 exec/s: 47714 rss: 42Mb L: 1832/3319 MS: 2 InsertRepeatedBytes-EraseBytes-
#5686604	REDUCE cov: 428 ft: 737 corp: 151/26Kb lim: 4096 exec/s: 47388 rss: 42Mb L: 382/3319 MS: 4 CrossOver-InsertByte-ChangeByte-EraseBytes-
#5695116	REDUCE cov: 428 ft: 737 corp: 151/26Kb lim: 4096 exec/s: 47459 rss: 42Mb L: 72/3319 MS: 2 EraseBytes-InsertByte-
#5696167	REDUCE cov: 428 ft: 737 corp: 151/26Kb lim: 4096 exec/s: 47468 rss: 42Mb L: 1796/3319 MS: 1 EraseBytes-
#5700303	REDUCE cov: 428 ft: 737 corp: 151/26Kb lim: 4096 exec/s: 47502 rss: 42Mb L: 48/3319 MS: 1 EraseBytes-
#5719956	REDUCE cov: 428 ft: 737 corp: 151/26Kb lim: 4096 exec/s: 47666 rss: 42Mb L: 1705/3319 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#5727126	DONE   cov: 428 ft: 737 corp: 151/26Kb lim: 4096 exec/s: 47331 rss: 42Mb
###### Recommended dictionary. ######
"\377\003" # Uses: 13423
"\022\006\010+\006\001" # Uses: 12651
"\377\377\377\377" # Uses: 12902
"p\000\000\000\000\000\000\000" # Uses: 12363
"\315\020" # Uses: 13205
"1\0230\021\006" # Uses: 13064
"\005\000" # Uses: 13397
"\0241\0230\021\006\000" # Uses: 12299
"\000\000\000\033" # Uses: 13038
"\377\377\377\011" # Uses: 13073
"\377\377\377\377\377\377\377\377" # Uses: 12478
"\003\000\000\000" # Uses: 13013
"\021\000\000\000\000\000\000\000" # Uses: 12360
"\226\000\000\000" # Uses: 13054
"1\0220\020" # Uses: 13006
"\213\000\000\000\000\000\000\000" # Uses: 12215
"\007\031\003\015;\007\377\377\005\000\376\377\210\001\000\376\377\210\001\376\377\003\376\201\315\020\371\201\371\000\377\377\210\001\376\377\003\000\007\000(\376\377\003\376\201\315\020\371\201\371\000\377\377\210\001\376\377\003" # Uses: 8917
"\007\031\003\015D\211\317\372\377\317\372\377\2100x\316\354\317\356\371\001\375w\201\377\377\377\377\377\352\2100x\316\354\317\356\371\377\375\226\000\000\000w\201\377\377\377\377\377\377\377\377\010\377\377\377\377\377\377\377\003w" # Uses: 8800
"\003\000" # Uses: 13136
"\377\377\377\377\377\377\377'" # Uses: 11817
"\004\000\000\000" # Uses: 12496
"\020\000\000\000\000\000\000\000" # Uses: 11761
"\000\000\000\000\000\000\001;" # Uses: 11828
"\012\000" # Uses: 12601
"\177\000\000\000" # Uses: 12145
"\005\263\377\201`" # Uses: 11779
"\000\000\000\000\000\000w0\005\000w\000\000\000\000w\377\003\000\000\000\000w\033w" # Uses: 9675
"\377\377\377\377\377\377\377\007" # Uses: 11259
"\016\000" # Uses: 11865
"\005\252\000?\337" # Uses: 10946
"\012\377\377\377\377\377\011\201\371\377" # Uses: 9532
"\000\376" # Uses: 10531
"\031\003\015\201\307\007\376\377\210\001\000\376\377\210\345\376\377\003\376\201\315\020\371\201\371\000\377\377\210\001\376\007\031\314\015;\007\377\377\005\000\376\377\210\001\000\376\377\210\001\376\377\003\376\201\315\020\371\201\371\000\377\377\377" # Uses: 6980
"\242\007\377\377\005\000\377\000w\375\367\377\003\376\201\315\020\371\201\371\000\377\377\210\001\376\377\003\000\007\000(\376\377\003\376\201\315\377\210\001\376\377\003\377\003\000\007\000\020\371\201\377\210\001\376\377\210\001\000\376\377\210\001" # Uses: 6991
"\001\000\000\000\000\000\000\000" # Uses: 9125
"1\202\001G0\202\001C\006\010+\006\001\005\005\007\031\003\015\202\0015\007\377\377\005\000\377\000w\375\3671\003\376\315\000\371\201\201\020\371\210\001\000\000\377\210\001\001\376\005\252\000?\337\377\003\000\007\201\315\020\371" # Uses: 6199
"\026\001\000\000\000\000\000\000" # Uses: 7597
"\377\377\377\377\377\377\000\235" # Uses: 7930
"\031\003\015\202\001\002\007\377\377\005\000\377\000w\375\3671\003\376\315\000\371\201\201\020\371\210\001\000\000\377\210\001\001\376\005\252\000?\337\377\003\000\007\201\315\020\371\201\371\007\031\003\015;\007\377\377\005\000\376\377\210\001" # Uses: 5739
"\241\000" # Uses: 8269
"\013\000" # Uses: 8136
"\376\377\377a" # Uses: 7414
"\377\377" # Uses: 6269
"\377\377\377\377\377\377\007\302" # Uses: 5082
"\177\000" # Uses: 5035
"\001\012" # Uses: 4713
"2\377\377\377" # Uses: 2400
"\015\000" # Uses: 2299
"\001\000\000\000\000\000u\036" # Uses: 1386
###### End of recommended dictionary. ######
Done 5727126 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.uCW4WJeztp corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.y9pMmapHk3 corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\033" # Uses: 25335
"m0ple.coFoae" # Uses: 24787
"lofcairnia" # Uses: 25074
"@\000\000\005" # Uses: 24647
"\000\000\000\000\000\000\000\017" # Uses: 25121
"\377\377\377\006" # Uses: 24814
"\001\000\000\000\000\000\000\013" # Uses: 24909
"m9plje.coFoae" # Uses: 24716
"U5\006" # Uses: 24429
"_\000\000\015" # Uses: 24682
"\377\377\377\377\377\377\377\270" # Uses: 24761
"\377\377\377\377\377\377\377\014" # Uses: 24657
"\253\373\371" # Uses: 24550
"de" # Uses: 24353
"U\004\010" # Uses: 24413
"\300\037\377\231" # Uses: 24545
"U\004\016" # Uses: 24544
"\001\000\000\000\000\000\000\005" # Uses: 24385
".mopxee0o+" # Uses: 24049
"\003\000\000\000\000\000\000\000" # Uses: 24363
"@\000\000\031" # Uses: 23982
"U\004\372" # Uses: 24449
".mxpee1o1" # Uses: 23803
"\377\000" # Uses: 24135
"U\004\001" # Uses: 24288
"\000\000\000\000" # Uses: 24254
".mxpeegoo" # Uses: 24150
"\000\000\000\200" # Uses: 23853
"\201\000\000\006" # Uses: 23997
"\377\377\377\377\377\377\377\377" # Uses: 24173
"\000\000\000\002" # Uses: 24311
"\000\000\000\240" # Uses: 23988
"UD\010" # Uses: 23838
"\226\000\000\000\000\000\000\000" # Uses: 23416
"\245\004\006" # Uses: 23286
"\200\000\000\002" # Uses: 22668
"?\000\000\005" # Uses: 22979
"moxpEe0oo" # Uses: 22845
"\301\000\000(" # Uses: 22898
".mxpee0oo" # Uses: 22760
"U\220\006" # Uses: 22048
"\377\377\024\377" # Uses: 21526
"U0\006" # Uses: 21484
"\377\021" # Uses: 20901
"\025@" # Uses: 21051
"A\000\000\031" # Uses: 20972
"\035\000\000\000\000\000\000\000" # Uses: 20611
"\247\004\006" # Uses: 20882
"\005\000\000\000\000\000\000\000" # Uses: 20471
"?\000\000\025" # Uses: 20476
"\031\000\000`" # Uses: 19675
"Mxpee0oo" # Uses: 19613
" \000" # Uses: 19697
"\001\000" # Uses: 19206
"\377\020" # Uses: 18930
"\001UUUUUUU" # Uses: 16705
"\000\000\000\000\000\000\0005" # Uses: 16737
"\001\014" # Uses: 16765
"\036\000\000\000\000\000\000\000" # Uses: 15580
"\000\000\000\000\000\000\000\011" # Uses: 15469
"\014\000\000@" # Uses: 14139
"\240\000\000\032" # Uses: 14089
"w\000\000\000\000\000\000\000" # Uses: 13779
"Ud\010" # Uses: 13686
" \000\000\020" # Uses: 13431
"\376\377\377\377\377\377\377\377" # Uses: 12476
"\000\377" # Uses: 9681
"\177\000\000\033" # Uses: 9167
"U\024\006" # Uses: 8074
"\020\000\000 " # Uses: 7949
"pEe0oo" # Uses: 7513
"mouftain view" # Uses: 7396
"\325\001" # Uses: 7293
"\001\237" # Uses: 7004
"\022\000\000\000" # Uses: 6256
"mountainornia" # Uses: 5380
"\001\000\000\002" # Uses: 4338
"\003\000\000\240" # Uses: 2824
###### End of recommended dictionary. ######
Done 37404619 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.y9pMmapHk3 corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.KFR5LBACG2 corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#41351579	NEW    cov: 740 ft: 1909 corp: 678/87Kb lim: 4580 exec/s: 449473 rss: 43Mb L: 795/2093 MS: 2 ChangeBit-CrossOver-
#41730605	NEW    cov: 740 ft: 1910 corp: 679/87Kb lim: 4580 exec/s: 443942 rss: 43Mb L: 81/2093 MS: 1 CopyPart-
#41906462	NEW    cov: 740 ft: 1911 corp: 680/88Kb lim: 4580 exec/s: 441120 rss: 43Mb L: 650/2093 MS: 2 CopyPart-CopyPart-
#42425332	NEW    cov: 740 ft: 1912 corp: 681/89Kb lim: 4580 exec/s: 432911 rss: 43Mb L: 795/2093 MS: 5 ChangeByte-CrossOver-CrossOver-ChangeByte-CrossOver-
#42865389	REDUCE cov: 740 ft: 1912 corp: 681/89Kb lim: 4580 exec/s: 424409 rss: 43Mb L: 348/2093 MS: 2 EraseBytes-InsertRepeatedBytes-
#43412528	NEW    cov: 740 ft: 1915 corp: 682/89Kb lim: 4580 exec/s: 413452 rss: 43Mb L: 650/2093 MS: 4 ChangeBinInt-CopyPart-ChangeBinInt-CopyPart-
#43815068	NEW    cov: 740 ft: 1916 corp: 683/90Kb lim: 4580 exec/s: 409486 rss: 43Mb L: 650/2093 MS: 5 ChangeBinInt-ChangeByte-CrossOver-ShuffleBytes-CopyPart-
#43851230	NEW    cov: 740 ft: 1917 corp: 684/91Kb lim: 4580 exec/s: 409824 rss: 43Mb L: 650/2093 MS: 2 CrossOver-CrossOver-
#43945587	NEW    cov: 740 ft: 1918 corp: 685/91Kb lim: 4580 exec/s: 406903 rss: 43Mb L: 795/2093 MS: 2 CrossOver-CrossOver-
#44016523	NEW    cov: 740 ft: 1919 corp: 686/92Kb lim: 4580 exec/s: 403821 rss: 43Mb L: 795/2093 MS: 1 CopyPart-
#44074779	NEW    cov: 740 ft: 1920 corp: 687/93Kb lim: 4580 exec/s: 404355 rss: 43Mb L: 650/2093 MS: 1 CopyPart-
#44083884	NEW    cov: 740 ft: 1921 corp: 688/94Kb lim: 4580 exec/s: 404439 rss: 43Mb L: 650/2093 MS: 5 CrossOver-ChangeBit-ChangeByte-CrossOver-EraseBytes-
#44178076	NEW    cov: 740 ft: 1924 corp: 689/94Kb lim: 4580 exec/s: 401618 rss: 43Mb L: 650/2093 MS: 2 ChangeByte-CopyPart-
#44193272	NEW    cov: 740 ft: 1925 corp: 690/95Kb lim: 4580 exec/s: 401757 rss: 43Mb L: 650/2093 MS: 1 CopyPart-
#44229064	NEW    cov: 740 ft: 1926 corp: 691/96Kb lim: 4580 exec/s: 402082 rss: 43Mb L: 795/2093 MS: 2 ShuffleBytes-CopyPart-
#44245141	NEW    cov: 740 ft: 1927 corp: 692/96Kb lim: 4580 exec/s: 402228 rss: 43Mb L: 650/2093 MS: 2 CrossOver-CopyPart-
#44280809	NEW    cov: 740 ft: 1928 corp: 693/97Kb lim: 4580 exec/s: 398926 rss: 43Mb L: 650/2093 MS: 3 ChangeBit-ChangeBinInt-CopyPart-
#44404537	NEW    cov: 740 ft: 1929 corp: 694/97Kb lim: 4580 exec/s: 396469 rss: 43Mb L: 650/2093 MS: 3 ChangeBit-CrossOver-CrossOver-
#44463875	NEW    cov: 740 ft: 1930 corp: 695/98Kb lim: 4580 exec/s: 396998 rss: 43Mb L: 155/2093 MS: 3 PersAutoDict-ChangeBit-CopyPart- DE: "\204\000\000\000\000\000\000\000"-
#44561467	REDUCE cov: 740 ft: 1930 corp: 695/98Kb lim: 4580 exec/s: 394349 rss: 43Mb L: 38/2093 MS: 2 EraseBytes-ChangeBinInt-
#45170037	NEW    cov: 740 ft: 1933 corp: 696/98Kb lim: 4580 exec/s: 386068 rss: 43Mb L: 795/2093 MS: 5 ChangeByte-PersAutoDict-CrossOver-ShuffleBytes-CrossOver- DE: "\000\000\000\000\000\000\000="-
#45787857	DONE   cov: 740 ft: 1933 corp: 696/98Kb lim: 4580 exec/s: 378412 rss: 43Mb
###### Recommended dictionary. ######
"\002\000\000\000" # Uses: 236381
"\021\000\000\000" # Uses: 101863
"ACNP" # Uses: 101994
"\021\002\000-" # Uses: 100896
"\003\000\000\000\000\000\000\000" # Uses: 100597
"\000\000\000\000\000\000\000\000" # Uses: 100351
"PNCA" # Uses: 100397
"\000\000\000\000\000\000\000\010" # Uses: 100069
"VUUUUUU\005" # Uses: 100225
"\005\000\000\000\000\000\000\000" # Uses: 100353
"\000\021C\273" # Uses: 99832
"\000\000\000\000\000\000\000=" # Uses: 99569
"DNAT" # Uses: 99985
"\002\000\000\000\000\000\000\000" # Uses: 99114
"\020\000\000\000\000\000\000\000" # Uses: 98528
"\377\377\377\377\377\377\377\377" # Uses: 97971
"\011CNP" # Uses: 98545
"\014\000\000\000\000\000\000\000" # Uses: 97197
"\377\377\377\377\377\377\377\011" # Uses: 96138
"Q\000\207\346" # Uses: 95628
"\376\377\377\377\377\377\377\377" # Uses: 95334
"\004\377\377\377\377\377\377\377" # Uses: 95508
"\"\000\000\000\000\000\000\000" # Uses: 94980
"\000:.\000\000\000\010\000" # Uses: 94651
"3\000\000\000\000\000\000\000" # Uses: 94862
"\261\000\000\000\000\000\000\000" # Uses: 90346
"\377\377\377\377\377\377\377\007" # Uses: 88881
"K\000\000\000\000\000\000\000" # Uses: 89104
"e\000\000\000\000\000\000\000" # Uses: 89434
"\000\000\000\000\000\000\000\004" # Uses: 82450
"\204\000\000\000\000\000\000\000" # Uses: 80819
"\010\000\000\000\000\000\000\000" # Uses: 76650
"BCNP" # Uses: 75983
"\000\000\000\000\000\000\000\255" # Uses: 75225
"\355\300P\207" # Uses: 75252
"\377\012" # Uses: 70966
"\203\000\021P" # Uses: 70420
"\001\000\000\000\000\000\000\000" # Uses: 68751
"QNCA" # Uses: 62860
"1\000\000\000\000\000\000\000" # Uses: 60168
"\260\000\000\000\000\000\000\000" # Uses: 55923
"\270\000\000\000\000\000\000\000" # Uses: 55975
"\001\000\000\000\000\000\000<" # Uses: 52800
"\001\000\000\000\000\000\000:" # Uses: 50419
"\033\000\000\000\000\000\000\000" # Uses: 47895
"ONCA" # Uses: 47875
"QNC2" # Uses: 46708
"\000\357\257\262" # Uses: 46352
"\255\000\000\000\000\000\000\000" # Uses: 38330
"1 p\027" # Uses: 24343
"\023\000\000\000\000\000\000\000" # Uses: 18605
"\256\000\000\000\000\000\000\000" # Uses: 12239
"s\002\000\000\000\000\000\000" # Uses: 11790
"\377\377\377\377\377\377\001n" # Uses: 10859
"\004\003\000\000\000\000\000\000" # Uses: 7917
###### End of recommended dictionary. ######
Done 45787857 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.KFR5LBACG2 corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.IUcHT4XQnk corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\376\377\377\377\377\377\377\007" # Uses: 3878
"\012\000\000\000\000\000\000\000" # Uses: 3808
"\017\000\000\000\000\000\000\000" # Uses: 3901
"\200\377\377\377\377\377\377\370" # Uses: 4012
"\001\000\000\000\000\000\000\020" # Uses: 3877
"\000\000\000\000\000\000\000\200" # Uses: 3968
"\016\000\000\000\000\000\000\000" # Uses: 3745
"~\000\000\000\000\000\000\000" # Uses: 3798
"\377\377\377\377\377\377\377\000" # Uses: 3676
"\001\000\000\000\000\000\000\010" # Uses: 3693
"\001\000\000\000\000\000\0014" # Uses: 3720
"\367\377\377\377\377\377\377\177" # Uses: 3650
"\254\252\252\252\252\252\252*" # Uses: 3694
"\377\377\377\377\377\377\377\037" # Uses: 3545
"\377\377\377\377\377\377\377\010" # Uses: 3534
"\252\252\252\252\252\252\252*" # Uses: 3522
"\001\000\000\000\000\000\000\007" # Uses: 3439
"\003\000\000\000\000\000\000\000" # Uses: 3383
"\001\000\000\000\000\000\0001" # Uses: 3395
"\177\000\000\000\000\000\000\000" # Uses: 3352
"\000\000\000\000\000\000\000\010" # Uses: 3409
"\377\377\377\377\377\377\377\002" # Uses: 3365
"\037\000\000\000\000\000\000\000" # Uses: 3224
"\377\002" # Uses: 3286
"\013\000\000\000\000\000\000\000" # Uses: 3268
"\032\000\000\000\000\000\000\000" # Uses: 3179
"+\000\000\000\000\000\000\000" # Uses: 3165
"\377\037\000\000\000\000\000\000" # Uses: 3064
"\034\000\000\000\000\000\000\000" # Uses: 3119
"\000\000\000\000\000\000\0009" # Uses: 3014
"\001\000\000\000\000\000\000\013" # Uses: 2974
"/\000\000\000\000\000\000\000" # Uses: 3015
"\001\000\000\000\000\000\000E" # Uses: 2837
"\006\000\000\000\000\000\000\000" # Uses: 2828
"\377\377\377\377\377\377\377/" # Uses: 2874
"\377\377\377\377\377\377\377\033" # Uses: 2762
"\000\000\000\000\000\000\002O" # Uses: 2844
"\000\000\000\000\000\000\0007" # Uses: 2738
"\377\377\377\377\377\377\377\177" # Uses: 2643
"\377\377\377\002" # Uses: 2669
"\000\000\000\000\000\000\000\265" # Uses: 2590
")\252\252\252\252\252\252\253" # Uses: 2453
"\002\000\000\000" # Uses: 2348
"\026\000\000\000\000\000\000\000" # Uses: 2326
"\000\000\000\000\000\000\000@" # Uses: 2353
"\001\000\000\000\000\000\000\243" # Uses: 2257
";\000\000\000\000\000\000\000" # Uses: 2257
"\000\000\000\000\000\000\000p" # Uses: 2251
"\003\377\377\377\377\377\377\377" # Uses: 2322
"\001\000\000\000\000\000\000\014" # Uses: 2224
"\377\377\377\377\377\377\377\023" # Uses: 2281
"\001\000\000\000\000\000\000\234" # Uses: 2287
"\000\000\000\000\000\000\000s" # Uses: 2022
"\001\000\000\000\000\000\000\030" # Uses: 1967
"\377\377\377\377\377\377\377\006" # Uses: 1926
"\000\000\000\000\000\000\000\014" # Uses: 1890
"\377\377\377\377\377\377\377:" # Uses: 1863
"\001\000\000\000\000\000\000\017" # Uses: 1866
"\001\000\000\000\000\000\000\022" # Uses: 1726
"\003\000" # Uses: 1747
"UUUUUUUU" # Uses: 1668
"\377\377\377\377\377\377\377\331" # Uses: 1635
"\203\000\000\000\000\000\000\000" # Uses: 1497
"\004\000\000\000" # Uses: 1470
"8\004\000\000\000\000\000\000" # Uses: 1318
"\002\377\377\377\377\377\377\377" # Uses: 1249
"V\000\000\000\000\000\000\000" # Uses: 1300
"\001\000\000\000\000\000\0002" # Uses: 1202
"\001\000\000\000\000\000\000\032" # Uses: 1150
"\000\000\000\000\000\000\0001" # Uses: 1054
"*\252\252\252\252\252\252\253" # Uses: 1000
"9\000\000\000\000\000\000\000" # Uses: 954
"\303\000\000\000\000\000\000\000" # Uses: 756
"\377\377\377\377\377\377\377<" # Uses: 592
"\001\000\000\000\000\000\000\015" # Uses: 402
"_\002\000\000\000\000\000\000" # Uses: 181
"u\000\000\000\000\000\000\000" # Uses: 55
"U\000\000\000\000\000\000\000" # Uses: 0
###### End of recommended dictionary. ######
Done 7831637 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.IUcHT4XQnk corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.pb521d6J5h corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 122
```
"0!0\011\006\005+\016\003\002\032\005\000\004\024\321\316\002\273\264=?\245\324\206G\375_\3045\240;\330\013\331" # Uses: 2653
"U\035$" # Uses: 2716
"\377\177" # Uses: 2692
"\333\001\000\000\000\000\000\000" # Uses: 2673
"\001\"" # Uses: 2618
"\024\000\000\000\000\000\000\000" # Uses: 2594
"\252\002" # Uses: 2622
"\377\377\377\377\377\377\377\002" # Uses: 2517
"\006\000\000\000\000\000\000\000" # Uses: 2545
"\377\377\377\377\377\377\006\355" # Uses: 2484
"\001\000\000\000\000\000\002\001" # Uses: 2488
"\255\000\000\000" # Uses: 2516
"\015\002\000\000\000\000\000\000" # Uses: 2408
"\314\001" # Uses: 2431
"\205\000\000\000\000\000\000\000" # Uses: 2368
"\312^\324\021:r\275[\260ts\244\263\200\336I\2154\222u" # Uses: 2379
"\007\000" # Uses: 2315
"\001\000\000\000\000\000\000\010" # Uses: 2392
"\001\000\000\000\000\000\003\354" # Uses: 2273
"\010\000\000\000\000\000\000\000" # Uses: 2306
"\001\237" # Uses: 2313
"\000\000\000\000\000\000\010\177" # Uses: 2238
"\000\233" # Uses: 2251
"\377\377\377\377\377\377\377\000" # Uses: 2158
"[k!\312V\033\017~\267\257\263\314.\313;\244ru\037S" # Uses: 2155
"\000\000\000\000\000\000\000\023" # Uses: 2265
"\020\000" # Uses: 2242
"\306\001\000\000" # Uses: 2222
"\011\000\000\200" # Uses: 2077
"\026\000" # Uses: 2162
"\377\377\377\377\377\377\377\240" # Uses: 2118
"\377\377\000\232" # Uses: 2132
"\003\237" # Uses: 2075
"0!0\011\006\005+\016\003\002\032\005\000\004\024\247w`\241o\020\246\300\017\263H>gW\006\222\234\211:\027" # Uses: 1978
"\001\000\000\014" # Uses: 2070
"0!0\011\006\005+\016\003\002\032\005\000\004\024\350\315\237\005\207\201$\220\005@\037\375kl\017\275T\312\330\024" # Uses: 2006
"U\035 " # Uses: 1998
"\001\000\000\000\000\000\001\274" # Uses: 1856
"\000\000\000\000" # Uses: 1859
"\001\000\001\010" # Uses: 1829
"\254\002\000\000\000\000\000\000" # Uses: 1790
"UU\035" # Uses: 1745
"\000\000\000\001" # Uses: 1716
"\000\000\000\000\000\000\000#" # Uses: 1722
"\024\010\000\000\000\000\000\000" # Uses: 1726
"U\035\021" # Uses: 1774
"\203\350\305\3155\372\342s\233=\203\016]\274\266\301Fd?\362" # Uses: 1684
"\332\377\377\377" # Uses: 1604
"\000\000\001\010" # Uses: 1764
"\377\377\000\017" # Uses: 1645
"\001\000\000\000\377\377\377\377" # Uses: 1627
"test intermediat\230\337\274\276" # Uses: 1486
"\007p" # Uses: 1532
"\373\377\377\377" # Uses: 1500
"\316;\313\261\356\274<\007\337\235\332\312=\007\351\004\360\360\020?" # Uses: 1415
"\377\377\377\017" # Uses: 1459
":\22503\206I}\236\035\357,\301\317\034\256\177\322L\305\\" # Uses: 1468
"\377\377\377\377\377\377\012\375" # Uses: 1439
"\000\000\000\000\000\000\001\253" # Uses: 1382
"\377\002" # Uses: 1386
"\3719{\006\355\351K\371x\215W\012X\317\306a\330R\030k" # Uses: 1250
"\002UUUUUUU" # Uses: 1192
"\030\002\000\000" # Uses: 1100
"0\015\217\011*\206H\206\367\015\001\001\013\005\000" # Uses: 1119
"\022\001\000\000\000\000\000\000" # Uses: 1014
"\001\000\000\000\000\000\001\003" # Uses: 1011
"U\035\034" # Uses: 949
"\377\377\377\377\377\377\377\030" # Uses: 937
"\001\000\000\000\000\000\000\202" # Uses: 707
"\000\000\000\000\000\000\001\030" # Uses: 528
"\376\377\377\377" # Uses: 566
"\001\233" # Uses: 507
"\001\000\000\000\000\000\000j" # Uses: 459
"\375\320" # Uses: 441
"\246\014\000\000\000\000\000\000" # Uses: 358
"\023\000\000\000\000\000\000\000" # Uses: 276
"gg\2138r\377\245*\177\350\331\352\356=\343P\343\245\227\253" # Uses: 202
"h\006\000\000\000\000\000\000" # Uses: 38
###### End of recommended dictionary. ######
Done 8164097 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.pb521d6J5h corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.LyUiUYdCep corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377X" # Uses: 17809
"\001\000\000\000\000\000\000)" # Uses: 17674
"-\000\000\000\000\000\000\000" # Uses: 17753
"\020\000\000 " # Uses: 18005
"+\006\001\004\001\2027\025" # Uses: 17778
"\003O" # Uses: 18098
"\200\000" # Uses: 18214
"\021\000\000 " # Uses: 17934
"=\035\017" # Uses: 18235
"\177\000\000\000" # Uses: 18165
"\036\000\000\000\000\000\000\000" # Uses: 17782
"\037\000\000\020" # Uses: 18128
"L\002\011#\000\000\000\000" # Uses: 17637
"\352\000\000\000" # Uses: 18282
"\001\000\000\200" # Uses: 17993
"+\006\001" # Uses: 17871
"1\000\000\340" # Uses: 17877
"\377\377\377\377\377\377\377\006" # Uses: 17773
"\025\013\200\035" # Uses: 18055
"U\035%" # Uses: 17925
"\002\000\000\000" # Uses: 17991
"U\035 " # Uses: 18023
"+\006\001\004\001\2027\025\002" # Uses: 17229
"\001\000\000\000\000\000\000T" # Uses: 17753
"\006\000\000\000\000\000\000\000" # Uses: 17475
"\000\000\000\000\000\000\000E" # Uses: 17634
"!\000\000\020" # Uses: 18051
"\004\000\000\000" # Uses: 17908
"\200\000\000\000" # Uses: 17905
"\253\252\252\252\252\252\252\002" # Uses: 17681
"U\025\021" # Uses: 17912
"~\377\377\377\377\377\377\377" # Uses: 17189
"\004\000" # Uses: 17746
"Y\000\000\000\000\000\000\000" # Uses: 17066
"\003\000\000\000" # Uses: 17639
"\201\000" # Uses: 17864
"\373\377\377\377" # Uses: 17580
"\371\377\377\377\377\377\377\177" # Uses: 17071
"\377\003" # Uses: 17515
"\000\000\000\000\000\000\000\222" # Uses: 17234
"9\003\000\000" # Uses: 17197
"U\025\023" # Uses: 17429
"\001\000\000\000\000\000\000G" # Uses: 16828
"\001\000\000\000\000\000\000\000" # Uses: 16918
"\000\000\000\000\000\000\000," # Uses: 16603
"\000\000" # Uses: 17038
"\017\000\000 " # Uses: 16756
"+\006\001\004\001\2027\025w" # Uses: 15675
"\005\000\000\000" # Uses: 15393
"U\026\037" # Uses: 15401
"\000\000\000\374" # Uses: 15327
"\031\000\000\000" # Uses: 15336
"W\035\016" # Uses: 15146
"\377\377\377\377\377\377\377\023" # Uses: 14764
"+\006\021" # Uses: 14936
"\377\377\377\377\377\377\000\200" # Uses: 14673
"\026\000\000\000\000\000\000\000" # Uses: 14646
"\001\000\000\006" # Uses: 15153
"O\035\016" # Uses: 14597
"\005\000\000\000\000\000\000\000" # Uses: 14627
"#\035\023" # Uses: 14566
"\377\377\377\177" # Uses: 13322
"\001\000" # Uses: 12726
"\001\272" # Uses: 12702
"\000\000\000\000\000\000\000\010" # Uses: 12038
"\001\000\000\004" # Uses: 12296
"\007\000\000\000\000\000\000\000" # Uses: 11001
"+\006\001\005\005\007\001\001" # Uses: 8388
"\000\000\000\200" # Uses: 8064
"\232\000" # Uses: 8085
"3\000\000\000\000\000\000\000" # Uses: 7120
"\220\035\037" # Uses: 6761
"U\035\011" # Uses: 6306
"\001\000\000\000\000\000\0003" # Uses: 5180
"\000\000\000\001" # Uses: 4936
"]\035\021" # Uses: 4442
"\377\377\377\376" # Uses: 1019
"\000\000\000\004" # Uses: 948
###### End of recommended dictionary. ######
Done 21089798 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.LyUiUYdCep corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.CT5lc6iORT corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"\375\320" # Uses: 15273
"\004\000\000\000\000\000\000\000" # Uses: 15013
"\377\377\377\017" # Uses: 15032
"\200\000\000\000" # Uses: 15076
"\000\000\000\000\000\000\000\000" # Uses: 14820
"\320\375\000\000" # Uses: 15136
"\376\000\000\000" # Uses: 14914
"\023\000" # Uses: 15229
"\011\252\252\252\252\252\252\252" # Uses: 14842
"\000\200" # Uses: 15002
"\001\000\000\000\000\000\001J" # Uses: 15059
"\376\377\377\377" # Uses: 14937
"\000\000\000\000" # Uses: 15034
"\001\000" # Uses: 15009
"\376\320" # Uses: 15005
"?\000\000\031" # Uses: 14721
" \000\000\021" # Uses: 14890
"\010\000" # Uses: 14750
"\001\000\000\024" # Uses: 14810
"\001\000\000\000\000\000\000\230" # Uses: 14961
"\001J" # Uses: 15143
"\231\000\000\000\000\000\000\000" # Uses: 14609
"\000\000\000\000\000\000\000\003" # Uses: 14705
"\377\377\377\377" # Uses: 14634
"\001\000\000\000\000\000\000\001" # Uses: 14682
"\377\377\377\377\377\377\377P" # Uses: 14521
"\377\377\377\377\377\377\377\012" # Uses: 14686
"\001\000\000\000\000\000\000\003" # Uses: 14508
"d\000\000\000" # Uses: 14744
"\377\377\377\377\377\377\377\227" # Uses: 14462
"\200\000" # Uses: 14758
"!\000\000\021" # Uses: 14541
"\227\000\000\000\000\000\000\000" # Uses: 14407
"@\000\000\007" # Uses: 14611
"\001\000\377\376" # Uses: 14413
"\001\000\000\000\000\000\000\015" # Uses: 14208
"j\000\000\000" # Uses: 14271
"\001\000\000r" # Uses: 14318
"\017\000\000\000\000\000\000\000" # Uses: 14134
"\020\000\000\000\000\000\000\000" # Uses: 14282
"\023\000\000\000" # Uses: 14365
"\311\000\000\000\000\000\000\000" # Uses: 14405
"\000\036" # Uses: 14252
"\001\010" # Uses: 14365
"\000\000\000\000\000\000\0003" # Uses: 14067
"\003\000\000\000\000\000\000\000" # Uses: 13972
"p\000\000\000\000\000\000\000" # Uses: 13839
"\300\000\000\036" # Uses: 13380
"\024\000\000\000\000\000\000\000" # Uses: 13392
"\377\377\035\006" # Uses: 13617
"\377\377\377\377\377\377\377y" # Uses: 13523
"\001\276" # Uses: 13481
"\377\377\377\377\377\377\377\316" # Uses: 13112
"\001\000\000\000\000\000\000\237" # Uses: 12891
"\012\000\000\000\000\000\000\000" # Uses: 12577
"\377\377\377a" # Uses: 12615
"\036\000\000\000" # Uses: 12533
"\376\377\000\000" # Uses: 12288
"\321\375" # Uses: 12238
"\021\000" # Uses: 11965
"}\247\000\000\000\000\000\000" # Uses: 11655
"\201\000\000\000" # Uses: 11801
"\014\000\000\000\000\000\000\000" # Uses: 11530
"\377\377\377\377\377\377\000\006" # Uses: 10895
"\001\000\000\000\000\000\000}" # Uses: 10347
"\377\377\377\033" # Uses: 10167
"\377\377\377\377\377\377\377\021" # Uses: 9873
"\035\000" # Uses: 10245
"\010\000\000\000\000\000\000\000" # Uses: 8844
"\001\000\000\020" # Uses: 8225
"!\000\000\020" # Uses: 7930
"\001\000\000\000\000\000\000\352" # Uses: 7752
"\300\000\000\002" # Uses: 4848
"\001\000\000\000\000\000\000\025" # Uses: 3427
";\000\000\000\000\000\000\000" # Uses: 3341
"\004UUUUUUU" # Uses: 2465
"\377\377\377\023" # Uses: 2290
"\001\000\000\000\000\000\000\004" # Uses: 1680
###### End of recommended dictionary. ######
Done 13726140 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.CT5lc6iORT corpus/parse_name`
```

