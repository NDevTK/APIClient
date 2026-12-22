# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: ec458df8ef8486fd6fedc2200e796ef278009c4f
run: https://github.com/NDevTK/APIClient/actions/runs/50920607290 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 18
```
  Downloaded serde_derive v1.0.228
  Downloaded tempfile v3.27.0
  Downloaded clap_lex v1.1.0
  Downloaded proc-macro2 v1.0.106
  Downloaded serde_core v1.0.228
  Downloaded toml_parser v1.1.2+spec-1.1.0
  Downloaded toml_writer v1.1.1+spec-1.1.0
  Downloaded crossbeam-deque v0.8.6
  Downloaded getrandom v0.4.2
  Downloaded rayon-core v1.13.0
  Downloaded serde v1.0.228
  Downloaded thiserror v2.0.18
  Downloaded clap_builder v4.6.0
  Downloaded rayon v1.12.0
  Downloaded hashbrown v0.17.1
  Downloaded winnow v1.0.3
  Downloaded syn v2.0.117
  Downloaded rustix v1.1.4
  Downloaded strsim v0.11.1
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
   Compiling serde_json v1.0.150
   Compiling rustix v1.1.4
   Compiling thiserror v2.0.18
   Compiling getrandom v0.4.2
   Compiling colorchoice v1.0.5
   Compiling anstyle-query v1.1.5
   Compiling rayon-core v1.13.0
   Compiling anstyle v1.0.14
   Compiling is_terminal_polyfill v1.70.2
   Compiling serde v1.0.228
   Compiling camino v1.2.2
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling anyhow v1.0.102
   Compiling semver v1.0.28
   Compiling strsim v0.11.1
   Compiling linux-raw-sys v0.12.1
   Compiling itoa v1.0.18
   Compiling winnow v1.0.3
   Compiling heck v0.5.0
   Compiling memchr v2.8.0
   Compiling current_platform v0.2.0
   Compiling cfg-if v1.0.4
   Compiling bitflags v2.11.1
   Compiling clap_lex v1.1.0
   Compiling clap_builder v4.6.0
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling once_cell v1.21.4
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling tempfile v3.27.0
   Compiling rayon v1.12.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 16.96s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.cm2xDH2oQM corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 202
```
"\003\320" # Uses: 232
"\000\000\000\000\000\000\000\020" # Uses: 243
"\037\377\377\377\377\377\377\377" # Uses: 216
"\001\000\000\000\000\000\000\022" # Uses: 211
"\001\000\000\000\000\000\000\005" # Uses: 233
"\001\000\000\000\000\000\003\214" # Uses: 232
"\001\005" # Uses: 225
"\000\000\000\000\000\000\0268" # Uses: 206
"L\000\000\000\000\000\000\000" # Uses: 234
"\036\002\001\000\000\000\000\000" # Uses: 235
"\004\377\377\377\377\377\377\377" # Uses: 208
"\026\000\000\000\000\000\000\000" # Uses: 219
"\000\000\000\000\000\000\000\356" # Uses: 218
"\001\010" # Uses: 219
"\325\000\000\000" # Uses: 222
"\000\035" # Uses: 214
"\377\003" # Uses: 215
"\001\000\000\000\000\000\000\002" # Uses: 178
"\001\000\000\000\000\000x\265" # Uses: 197
"\035\000\000\000" # Uses: 229
"\000\000\000\002" # Uses: 195
"\017\000\000\000\000\000\000\000" # Uses: 187
"\021\000\000\000\000\000\000\000" # Uses: 169
"\376\377\377\357" # Uses: 188
"\000\032N\260" # Uses: 155
"\022\000" # Uses: 164
"\022\000\000\000\000\000\000\000" # Uses: 179
"\002\320" # Uses: 161
"\377\377\377\377\377\377\006{" # Uses: 160
"\001\000\000\000\000\000\000\001" # Uses: 147
"\377\377\377\006" # Uses: 163
"\001\006" # Uses: 174
"\377\005" # Uses: 162
"\036\002" # Uses: 162
"\001\016" # Uses: 153
"\005\000\000\000" # Uses: 147
"\020\000\000\000" # Uses: 141
"\016\000" # Uses: 156
"\000\000\002\320" # Uses: 149
"\377\377\377\377\377\377\001\206" # Uses: 150
"\377\377\377\023" # Uses: 141
"\000\000\000\000\000\000\000 " # Uses: 137
"\000\010\000\000" # Uses: 145
"\213O\032\000" # Uses: 154
" \377\377\377\377\377\377\377" # Uses: 131
"\377\377\377\377\377\376\377\377" # Uses: 140
"\001\000\000\000\000\000\002\033" # Uses: 117
"\337\000\000\003" # Uses: 131
"\030\000\000\000\000\000\000\000" # Uses: 141
"8\004\000\000\000\000\000\000" # Uses: 132
"\001\000\001\000" # Uses: 121
"!\000\000\000\000\000\000\000" # Uses: 124
"Z\000\000\000\000\000\000\000" # Uses: 108
"4\000" # Uses: 93
"\000\000\000\000\000\000\000\013" # Uses: 104
"\016\000\000\000" # Uses: 108
"\001\000\000\000\000\000\000\320" # Uses: 85
"\000\000\000\000\000\000\000\010" # Uses: 76
"\007\000\000\000\000\000\000\000" # Uses: 91
"\001\000\000\005" # Uses: 73
">\002" # Uses: 64
"\001\000\000\007" # Uses: 87
"\000\000\000\000\000\000\000\274" # Uses: 65
"\000\000\000\275" # Uses: 62
"\323k\376\000" # Uses: 60
"\020\000\000\000\000\000\000\000" # Uses: 62
"\377\377\377\377\377\377\377/" # Uses: 54
"\001\000\000\362" # Uses: 48
"\003\000" # Uses: 39
"\000\000\000\006" # Uses: 29
"\000\010\000\000\000\000\000\000" # Uses: 25
"\036\377\377\377\377\377\377\377" # Uses: 16
"\337\377\377\377\377\377\377\377" # Uses: 21
"\001\000\000B" # Uses: 13
"OJp\000" # Uses: 12
"\377\377\377\375" # Uses: 14
"\377\377\377\365" # Uses: 14
"\001\004" # Uses: 13
###### End of recommended dictionary. ######
Done 534434 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.cm2xDH2oQM corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.mMeZTcL1mC corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\003\000" # Uses: 1704
"\277\000\000\026" # Uses: 1813
"\000\000\000\000\000\000\0006" # Uses: 1687
"0\015\006\011*\206H\206\365\015\001\001\013\005\000" # Uses: 1703
"\377\377\377\011" # Uses: 1668
"\243\342#" # Uses: 1628
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 L\013_\247\021W+\210yr\271z\014x\310\215\214}\177J4d\370EP\326\315\355\227m\034v" # Uses: 1624
"\000\000\000\000\000\000\014r" # Uses: 1662
"\035\000\000\000" # Uses: 1678
"\001\024" # Uses: 1656
"\377\377\377\377\377\377\377\003" # Uses: 1617
"\214\002\000\000\000\000\000\000" # Uses: 1602
"\001\210" # Uses: 1631
"\200\035\017" # Uses: 1560
"\365\004\000\000\000\000\000\000" # Uses: 1597
"\001\023" # Uses: 1570
"\375\377\377\377" # Uses: 1419
"\377\377\377\377\377\377\001\342" # Uses: 1481
"\001\000" # Uses: 1431
"\377\004" # Uses: 1439
"\376\377\377\377" # Uses: 1447
"\007\377\377\377\377\377\377\377" # Uses: 1420
"(\000\000\000" # Uses: 1433
"\003\000\000\000" # Uses: 1323
" \000\000\010" # Uses: 1364
"w\003\000\000" # Uses: 1338
"\330\377\377\377" # Uses: 1322
"\334\033\000\000\000\000\000\000" # Uses: 1309
"\001\000\000\000\000\000\000\004" # Uses: 1324
"\007\000\000\000\000\000\000\000" # Uses: 1245
"\034\000\000\000\000\000\000\000" # Uses: 1222
"\032\000\000\300" # Uses: 1200
"\374\377\377\377" # Uses: 1095
"\006\377\377\377\377\377\377\377" # Uses: 1138
"\000\000\000\000\000\000\003\270" # Uses: 1039
"\000\027" # Uses: 972
"\243\003\000\000\000\000\000\000" # Uses: 967
"\201\000\000\003" # Uses: 859
"\006+\001" # Uses: 922
"\270\003\000\000\000\000\000\000" # Uses: 874
"\001\015" # Uses: 794
"\020\000\000\000\000\000\000\000" # Uses: 832
"\377\017" # Uses: 788
"\001\000\000\020" # Uses: 782
"rC2/\2112<\037E\005\000\321H\266\217\003z\001R8" # Uses: 803
"\177\000" # Uses: 708
"\000\000\000\004" # Uses: 727
"l\270\376\246tD\227p\355\376\313$8\220*\251aH\373\353" # Uses: 704
"\001\000\000\000\000\000\000\027" # Uses: 671
"\377\377\377\377\377\377\377\007" # Uses: 694
"\000\000\000\376" # Uses: 667
"\370\377\377\377" # Uses: 639
"\035U%" # Uses: 613
"\014\000" # Uses: 581
"\001*" # Uses: 536
"\377\377\377\375" # Uses: 529
"\377\377\377\030" # Uses: 469
"\000\000\000\000\000\000\000\027" # Uses: 405
"\001\000\000\000\000\000\000\002" # Uses: 429
"\001\000\000\000\000\000\002\213" # Uses: 406
"\000\000\000\000\000\000\003\371" # Uses: 412
"\201\000\000\000" # Uses: 374
"\020\001\000\000" # Uses: 362
"\377\377\377\020" # Uses: 349
"\377\014" # Uses: 333
"\377\020" # Uses: 303
"\000\000\000\000\000\000\000\020" # Uses: 341
"\177\377\377\377\377\377\377\377" # Uses: 267
"\000\200" # Uses: 217
"\377\005" # Uses: 220
"\001\000\000\000\000\000\000\022" # Uses: 221
"x\000\000\000" # Uses: 206
"\004\000" # Uses: 227
"\377\377\377\370" # Uses: 187
"\002\000\000\000" # Uses: 114
"\001\000\000\000\000\000\003\240" # Uses: 71
"\240\000\000\003" # Uses: 36
"\001\000\000\006" # Uses: 28
###### End of recommended dictionary. ######
Done 4507439 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.mMeZTcL1mC corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.SY6Ia5ser0 corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#54503287	REDUCE cov: 438 ft: 821 corp: 217/8175b lim: 4096 exec/s: 612396 rss: 42Mb L: 44/133 MS: 4 EraseBytes-InsertByte-ChangeBit-ChangeBit-
#54620615	REDUCE cov: 438 ft: 821 corp: 217/8163b lim: 4096 exec/s: 613714 rss: 42Mb L: 32/133 MS: 3 InsertByte-CrossOver-EraseBytes-
#54672181	REDUCE cov: 438 ft: 821 corp: 217/8159b lim: 4096 exec/s: 607468 rss: 42Mb L: 28/133 MS: 1 EraseBytes-
#55250778	REDUCE cov: 438 ft: 821 corp: 217/8158b lim: 4096 exec/s: 613897 rss: 42Mb L: 9/133 MS: 2 EraseBytes-ChangeBinInt-
#55460103	REDUCE cov: 438 ft: 821 corp: 217/8155b lim: 4096 exec/s: 609451 rss: 42Mb L: 16/133 MS: 5 PersAutoDict-InsertByte-EraseBytes-CopyPart-ChangeByte- DE: "\006\000\000\000\000\000\000\000"-
#55657132	REDUCE cov: 438 ft: 821 corp: 217/8154b lim: 4096 exec/s: 611616 rss: 42Mb L: 15/133 MS: 4 PersAutoDict-InsertByte-ChangeBinInt-EraseBytes- DE: "\001\000\000\000"-
#56129059	REDUCE cov: 438 ft: 821 corp: 217/8153b lim: 4096 exec/s: 610098 rss: 42Mb L: 14/133 MS: 2 ChangeByte-EraseBytes-
#61444747	REDUCE cov: 438 ft: 821 corp: 217/8151b lim: 4096 exec/s: 608363 rss: 42Mb L: 26/133 MS: 3 CMP-ChangeBinInt-EraseBytes- DE: "\001\000\000\000\000\000\000\000"-
#61466691	REDUCE cov: 438 ft: 821 corp: 217/8146b lim: 4096 exec/s: 608581 rss: 42Mb L: 21/133 MS: 4 ChangeASCIIInt-InsertByte-ChangeByte-EraseBytes-
#61671477	REDUCE cov: 438 ft: 821 corp: 217/8143b lim: 4096 exec/s: 610608 rss: 42Mb L: 18/133 MS: 1 EraseBytes-
#64165354	REDUCE cov: 438 ft: 821 corp: 217/8142b lim: 4096 exec/s: 611098 rss: 42Mb L: 7/133 MS: 2 ChangeBinInt-EraseBytes-
#67108864	pulse  cov: 438 ft: 821 corp: 217/8142b lim: 4096 exec/s: 610080 rss: 42Mb
#68106446	REDUCE cov: 438 ft: 821 corp: 217/8141b lim: 4096 exec/s: 608093 rss: 42Mb L: 8/133 MS: 2 EraseBytes-ChangeBit-
#68247514	REDUCE cov: 438 ft: 821 corp: 217/8133b lim: 4096 exec/s: 609352 rss: 42Mb L: 75/133 MS: 3 CMP-EraseBytes-ChangeByte- DE: "*R"-
#70326890	REDUCE cov: 438 ft: 821 corp: 217/8132b lim: 4096 exec/s: 611538 rss: 42Mb L: 74/133 MS: 1 EraseBytes-
#71099469	REDUCE cov: 438 ft: 821 corp: 217/8131b lim: 4096 exec/s: 612926 rss: 42Mb L: 13/133 MS: 4 ShuffleBytes-ChangeBinInt-ChangeByte-EraseBytes-
#72271061	REDUCE cov: 438 ft: 821 corp: 217/8130b lim: 4096 exec/s: 612466 rss: 42Mb L: 5/133 MS: 2 ChangeBit-EraseBytes-
#73354770	REDUCE cov: 438 ft: 821 corp: 217/8128b lim: 4096 exec/s: 611289 rss: 42Mb L: 17/133 MS: 4 ChangeByte-InsertByte-ChangeBinInt-EraseBytes-
#73572100	DONE   cov: 438 ft: 821 corp: 217/8128b lim: 4096 exec/s: 608033 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\001" # Uses: 115046
"\012\000\000\000\000\000\000\000" # Uses: 115097
"*\004" # Uses: 119545
"\000\000" # Uses: 119366
"\377\377\377\377\377\377\377[" # Uses: 114709
"\315\000" # Uses: 118920
"\001\000\000\000\000\000\000\022" # Uses: 114995
" \000\000\020" # Uses: 118835
"\001\000\000\000\000\000\000\031" # Uses: 114977
"\377\377\377\377\377\377\377\011" # Uses: 114351
"*\003" # Uses: 119421
"*\321" # Uses: 119692
"\377\377\377\377\377\377\377\024" # Uses: 114549
"\337\000\000*" # Uses: 118889
"\201\000\000\000" # Uses: 118917
"\377\377\377\011" # Uses: 119631
"\000\000\000\000\000\000\000\000" # Uses: 114505
"\376\377\377\377\377\377\377\377" # Uses: 114825
"\027\000\000\200" # Uses: 118357
"\201\001\000\000\000\000\000\000" # Uses: 114427
"\001\000\000\015" # Uses: 119234
"\014\000\000\000" # Uses: 118428
"\006\000\000\000\000\000\000\000" # Uses: 115054
"\037\000\000\020" # Uses: 118218
"\001\007" # Uses: 119189
"\000\002" # Uses: 120071
"\001\000\000\000\000\000\000\003" # Uses: 115384
"0\003" # Uses: 119452
"*\002" # Uses: 119618
"K\000\000\000\000\000\000\000" # Uses: 114087
"\000\000\000\000" # Uses: 117979
"\001\000\000\000\000\000\000\013" # Uses: 114411
"\367\204" # Uses: 118831
"<\000\000\000\000\000\000\000" # Uses: 114154
"\013\000\000\000" # Uses: 118268
"\001\003" # Uses: 119323
"\377\377\377\377" # Uses: 118265
"\016\003" # Uses: 119017
"\000\000\000\007" # Uses: 118668
"2\003" # Uses: 119536
"\030\000\000\000" # Uses: 118052
"**" # Uses: 118834
"\012\000" # Uses: 119074
"\031\000\000\200" # Uses: 118253
"\000\000\000\000\000\000\000\002" # Uses: 113442
"\341\000?\200" # Uses: 118880
"\006\000" # Uses: 118516
"\001\000\000\000\000\000\000\000" # Uses: 113719
"\002*" # Uses: 117363
"\020\000\000 " # Uses: 113779
"\021\000" # Uses: 104761
"\011\000" # Uses: 92410
"&0" # Uses: 79050
"2\004" # Uses: 70698
"\007\000" # Uses: 62384
"\001\000\000\000" # Uses: 29558
"*\252" # Uses: 29957
"*R" # Uses: 8040
###### End of recommended dictionary. ######
Done 73572100 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.SY6Ia5ser0 corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.2hq3UouNNC corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\322\000\000\000\000\000\000\000" # Uses: 5097
",\000\000\000\000\000\000\000" # Uses: 5308
"htt0://example.com/foo.crl" # Uses: 5206
"\001\000\000\000\000\000\001!" # Uses: 5175
"U\035$" # Uses: 5241
"\000\000\000\000\000\000\000\001" # Uses: 5114
"\377\377\377\214" # Uses: 5182
"\000\000\000\000\000\000\000\246" # Uses: 5184
"\377\377\377\377\377\377\377\003" # Uses: 5066
"\014\000" # Uses: 5235
"\037\000" # Uses: 5128
"\377\377\377\377\377\377\377\332" # Uses: 4955
"\377\377\377\377\377\377\377\002" # Uses: 5136
"\004\000\000\000\000\000\000\000" # Uses: 5124
"\026\000" # Uses: 5018
"U\035%" # Uses: 5139
"\000\000\000\000\000\000\000\351" # Uses: 5067
"1\0350\033\006\003U\004\003\014\024test\000\020ntermediate ca" # Uses: 5059
"U\035[" # Uses: 5104
"\001\000\000\000\000\000\000\024" # Uses: 4944
"http://lepa.exmcom/FOO.CRL" # Uses: 4991
"=\001\000\000\000\000\000\000" # Uses: 4930
"\000\000\000\000\000\000\001\334" # Uses: 4810
"\375\000\000\000\000\000\000\000" # Uses: 4882
"\376\376" # Uses: 4940
"\377\376" # Uses: 4970
"n\217\002\000\000\000\000\000" # Uses: 4759
"1\0350\033\006\003?\004\003\014\024test intermediate ca" # Uses: 4833
"\001\000\000\003" # Uses: 4699
"\013\000\000@" # Uses: 4802
"\036\000\000@" # Uses: 4766
"\000\000\000\200" # Uses: 4767
"1\0350\033\006\003U\004\003\014\024test interm\256diate ca" # Uses: 4787
"\000\000\000\366" # Uses: 4795
"\001\000\000\005" # Uses: 4802
"\000\000\375\320" # Uses: 4761
"\327\377\377\377" # Uses: 4472
"\002\000\000\200" # Uses: 4535
"\240\000\000\003" # Uses: 4527
"\177\000\000\011" # Uses: 4625
"1\02181" # Uses: 4383
"\377\377\377\377\377\377\377\345" # Uses: 4347
"A\000\000\032" # Uses: 4300
"1\0350\033\006\003U\004\003\014\024test nntermediate ca" # Uses: 4128
"\001\000\000\000\000\000\003\024" # Uses: 4072
"\000\000\000\000\000\000\002&" # Uses: 4008
"\377\035" # Uses: 3990
"\240\000" # Uses: 3927
"\027\000\000\000" # Uses: 3902
"\011\000\000\000\000\000\000\000" # Uses: 3866
"\377\377\377\377\377\377\377\022" # Uses: 3805
"\004\000" # Uses: 3630
"\025\000" # Uses: 3437
"\253\252\252\252\252\252\252\002" # Uses: 3303
"\002UUUUUUU" # Uses: 3387
"TUUUUUU\001" # Uses: 3295
"\000UUUUUUU" # Uses: 3279
"\351\000\000\000\000\000\000\000" # Uses: 3200
"\377\377\377\377\377\377\000I" # Uses: 3174
"g\000\000\000\000\000\000\000" # Uses: 2970
"\377\377\377\377\377\377\377\346" # Uses: 2916
"\377\033" # Uses: 2833
"/t:hpt/example.com/foo.crl" # Uses: 2684
"\001\000\000\020" # Uses: 2408
"\000\004" # Uses: 2235
"\201\000" # Uses: 2159
"\000\000\000\000\000\000\005\272" # Uses: 1975
"1\0350\033\006\003U\004:\014\024test intermediate ca" # Uses: 1992
"\003\252\252\252\252\252\252\252" # Uses: 2010
"1\0350\033\006\003U\004\003\014\024tect intermediate ca" # Uses: 1235
"@\000\000\032" # Uses: 1034
"\271\000" # Uses: 920
"\000\000\000\000\000\000\000\024" # Uses: 843
"\033\000\000@" # Uses: 646
"(\000\000\000\000\000\000\000" # Uses: 565
"\000\000\000\000\000\000\000\035" # Uses: 421
"\200\000\000\006" # Uses: 262
"\007\000\000\200" # Uses: 185
###### End of recommended dictionary. ######
Done 9977947 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.2hq3UouNNC corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.BScFipzXjb corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\013" # Uses: 7949
"\000\000\000\011" # Uses: 7884
"\024\000" # Uses: 7970
"\001\000\000\000\000\000\000\012" # Uses: 7844
"\023\000" # Uses: 7926
"\010\000\000\000\000\000\000\000" # Uses: 7840
"\004\000" # Uses: 8053
"V\000\000\000" # Uses: 7735
"\377\377\377\376" # Uses: 7736
"NumaPntr" # Uses: 7625
"\000\000\000\016" # Uses: 7812
"s\32722" # Uses: 7802
"NotAfter" # Uses: 7777
"\016\000\000\000" # Uses: 7764
"\011\000\000\000\000\000\000\000" # Uses: 7563
"\364\377\377\377" # Uses: 7587
"\001\005" # Uses: 7536
"\365\377\377\377" # Uses: 7584
"7\000\000\000\000\000\000\000" # Uses: 7500
"\000\000\000\000\000\000\000\001" # Uses: 7390
"\206\000" # Uses: 7402
"LimitedSupe" # Uses: 7111
"\007\000\000\000\000\000\000\000" # Uses: 7181
"\015\000" # Uses: 7085
"\001\010" # Uses: 7093
"\005\000" # Uses: 6912
"Sequen" # Uses: 7029
"\371\377\377\377" # Uses: 7092
"NumaGl56rlA" # Uses: 7037
"}\000\000\000\000\000\000\000" # Uses: 6973
"\000\000\000\000\000\000\000W" # Uses: 6806
"\222\000\000\000\000\000\000\000" # Uses: 6954
"Num@arents" # Uses: 6775
"\000\000\0009" # Uses: 6638
"\002\000\000\000\000\000\000\000" # Uses: 6498
"\021\000\000\000\000\000\000\000" # Uses: 6368
"\012\013\000\000\000\000\000\000" # Uses: 6280
"\014\314\314\313" # Uses: 6287
"ContentTy" # Uses: 5985
"\273\304kk\356)\000\000" # Uses: 6014
"\377\377\377\005" # Uses: 5882
"\376\377\377\377\377\377\377\003" # Uses: 6087
"\000\000)\356kp-\010" # Uses: 5950
"\001\000\000\000\000\000\000\024" # Uses: 5932
"\377\007" # Uses: 5893
"NumaPntres" # Uses: 5837
"\377\377\377\367" # Uses: 5841
"\376\377\377\370" # Uses: 5638
"\035\000" # Uses: 5709
"3\000\000\000" # Uses: 5240
"\370\377\377\377" # Uses: 5208
"/\006\000\000\000\000\000\000" # Uses: 5156
"\377\377\377\377\377\377\377\275" # Uses: 5078
"\312\314\314\014" # Uses: 5003
";ontentTy" # Uses: 4776
"\001\016" # Uses: 4802
"\000\000\000\000\000\000\0004" # Uses: 4462
"\000\000\000\000\000\000\000)" # Uses: 4231
"\014\000\000\000" # Uses: 3848
"\305b\027\267\250(\3074\034\012\347\245\220\330y\015M\357SfR\346\012\345\270\275\372&\227\217\340\234" # Uses: 3667
"\001\000\000\000-\330pf" # Uses: 3592
".\001\000\000\000\000\000\000" # Uses: 3601
"TP\000\000\000\000\000\000" # Uses: 2882
"*\000\000\000" # Uses: 2839
"\377\377\377\377\377\377\0118" # Uses: 2792
"Seque/ce" # Uses: 2623
"\377\011" # Uses: 2569
"Limi" # Uses: 2527
"\000\000\000\000\000\000\000\013" # Uses: 2376
"[\372\000\000\000\000\000\000" # Uses: 2301
"ConttTy" # Uses: 2144
"\000\000\000\200\000\000\000\000" # Uses: 1504
"\016\000" # Uses: 1221
"\001\000\000\005" # Uses: 1101
"CjnTy;ce" # Uses: 1114
"\377\377\377\364" # Uses: 1007
"\000\000\000\367" # Uses: 764
"\377\377\377T" # Uses: 756
###### End of recommended dictionary. ######
Done 21142599 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.BScFipzXjb corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.JB0C1RtoF7 corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\020" # Uses: 3842
"\377\377\377\377\377\377\3772" # Uses: 3858
"\377\377" # Uses: 4013
".\000\000\000\000\000\000\000" # Uses: 3874
"0\000\000\000\000\000\000\000" # Uses: 3637
"\377\376" # Uses: 3836
"\357\315" # Uses: 3766
"\377\377\377\377" # Uses: 3763
"\001\000\000\000\000\000\000." # Uses: 3645
"\200\000" # Uses: 3670
"\001\00016" # Uses: 3718
"\377\377\377\377\377\377\377\007" # Uses: 3636
"\001\00012" # Uses: 3702
"\025\002\000\000\000\000\000\000" # Uses: 3594
"\003\000" # Uses: 3476
"\000\000\000\005" # Uses: 3568
"\001\000\377\376" # Uses: 3590
"\000\000\000\000\000\000\000\010" # Uses: 3305
"9\000\000\000\000\000\000\000" # Uses: 3229
"U0" # Uses: 3388
"6Z" # Uses: 3296
"\001\000\000\000\000\000\000}" # Uses: 2906
"\001\000yy" # Uses: 3077
"\0014\000\000" # Uses: 3101
"8\000\000\000\000\000\000\000" # Uses: 3069
"\005\001\000\000" # Uses: 3079
"\375\377\000\000" # Uses: 2904
"\001\000\000\000" # Uses: 2966
"\314\010\000\000\000\000\000\000" # Uses: 2890
"\001\000\000\000\000\000\000\210" # Uses: 2910
"\361\375\000\000" # Uses: 2909
"\017\030" # Uses: 2846
"\177\000\000\000" # Uses: 2847
"\024\000\000\000\000\000\000\000" # Uses: 2693
"\027\000\000\000\000\000\000\000" # Uses: 2811
"\377\377\000\002" # Uses: 2846
"41" # Uses: 2683
"\374\320" # Uses: 2593
"\000\000\000 " # Uses: 2564
"\001\000\316\313" # Uses: 2495
"\0045" # Uses: 2405
"\000\001\364\373" # Uses: 2398
"202\017" # Uses: 2362
"\377\377\377\377\377\377\377\005" # Uses: 2325
"\033\000\000\000\000\000\000\000" # Uses: 2305
"\000\000\000T" # Uses: 2233
"\001\000\377\003" # Uses: 2163
"\377\377\377\377\377\377\3773" # Uses: 2021
"\3751\000\000" # Uses: 1999
"\000*" # Uses: 1982
"\000\000\000\000\000\000\000\030" # Uses: 1799
",8\000\000" # Uses: 1745
"66" # Uses: 1670
"'\000\000\000" # Uses: 1645
"\377\377\377\377\377\377\377\013" # Uses: 1615
"#\000\000\000\000\000\000\000" # Uses: 1509
"\004\000\000\000\000\000\000\000" # Uses: 1403
"\314\316\000\000" # Uses: 1410
")\000\000\000\000\000\000\000" # Uses: 1343
"\000\000" # Uses: 1373
"\026\000\000\000" # Uses: 1440
"36" # Uses: 1178
"\001\000\000\000\000\000\000\032" # Uses: 1073
"\035\000\000\000\000\000\000\000" # Uses: 1042
"\377\377\377\377\377\377\377\003" # Uses: 799
"\026\000\000@" # Uses: 705
"1\000\000\000\000\000\000\000" # Uses: 669
"\377\377\377\377\377\377\377\031" # Uses: 671
"\023\000" # Uses: 607
"\317\375" # Uses: 596
"\377\020" # Uses: 522
"\252\000" # Uses: 481
"=\000\000\000\000\000\000\000" # Uses: 392
"aD" # Uses: 196
"Z\357" # Uses: 130
"\004\001" # Uses: 130
"62" # Uses: 70
"\317\313" # Uses: 48
###### End of recommended dictionary. ######
Done 5756867 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.JB0C1RtoF7 corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.fWryBeyLR7 corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 88
```
#2185543	REDUCE cov: 2097 ft: 14025 corp: 3449/464Kb lim: 810 exec/s: 25413 rss: 42Mb L: 41/784 MS: 1 EraseBytes-
#2185775	NEW    cov: 2097 ft: 14026 corp: 3450/465Kb lim: 810 exec/s: 25415 rss: 42Mb L: 776/784 MS: 2 ChangeByte-CopyPart-
#2185806	REDUCE cov: 2097 ft: 14026 corp: 3450/465Kb lim: 810 exec/s: 25416 rss: 42Mb L: 22/784 MS: 1 EraseBytes-
#2186517	REDUCE cov: 2097 ft: 14026 corp: 3450/465Kb lim: 810 exec/s: 25424 rss: 42Mb L: 396/784 MS: 1 EraseBytes-
#2186774	NEW    cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25427 rss: 42Mb L: 530/784 MS: 2 CopyPart-ChangeBit-
#2187361	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25434 rss: 42Mb L: 190/784 MS: 2 CopyPart-EraseBytes-
#2187457	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25435 rss: 42Mb L: 10/784 MS: 1 EraseBytes-
#2187734	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25438 rss: 42Mb L: 12/784 MS: 2 ChangeByte-EraseBytes-
#2187955	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25441 rss: 42Mb L: 219/784 MS: 1 EraseBytes-
#2188332	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25445 rss: 42Mb L: 96/784 MS: 2 ShuffleBytes-EraseBytes-
#2188569	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25448 rss: 42Mb L: 625/784 MS: 2 ChangeASCIIInt-EraseBytes-
#2188610	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25448 rss: 42Mb L: 294/784 MS: 1 CrossOver-
#2188756	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25450 rss: 42Mb L: 277/784 MS: 1 EraseBytes-
#2189023	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25453 rss: 42Mb L: 152/784 MS: 2 ChangeByte-EraseBytes-
#2189181	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25455 rss: 42Mb L: 10/784 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#2189189	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25455 rss: 42Mb L: 27/784 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#2189221	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25456 rss: 42Mb L: 150/784 MS: 2 ChangeASCIIInt-EraseBytes-
#2189583	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25460 rss: 42Mb L: 100/784 MS: 2 ChangeBit-EraseBytes-
#2189839	REDUCE cov: 2098 ft: 14027 corp: 3451/465Kb lim: 810 exec/s: 25463 rss: 42Mb L: 88/784 MS: 1 EraseBytes-
#2189885	NEW    cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25463 rss: 42Mb L: 800/800 MS: 1 CopyPart-
#2190133	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25173 rss: 42Mb L: 11/800 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#2190340	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25176 rss: 42Mb L: 25/800 MS: 2 ChangeByte-EraseBytes-
#2190564	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25178 rss: 42Mb L: 357/800 MS: 4 CopyPart-ChangeASCIIInt-InsertByte-EraseBytes-
#2190660	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25180 rss: 42Mb L: 46/800 MS: 1 EraseBytes-
#2191147	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25185 rss: 42Mb L: 32/800 MS: 2 InsertByte-EraseBytes-
#2191238	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25186 rss: 42Mb L: 101/800 MS: 1 EraseBytes-
#2191314	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 810 exec/s: 25187 rss: 42Mb L: 24/800 MS: 1 EraseBytes-
#2192268	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25198 rss: 42Mb L: 36/800 MS: 4 InsertByte-CMP-ShuffleBytes-EraseBytes- DE: "fe00:\317\317"-
#2192415	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25200 rss: 42Mb L: 73/800 MS: 2 ChangeByte-EraseBytes-
#2192481	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25200 rss: 42Mb L: 13/800 MS: 1 EraseBytes-
#2192528	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25201 rss: 42Mb L: 25/800 MS: 2 ChangeByte-EraseBytes-
#2192635	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25202 rss: 42Mb L: 284/800 MS: 2 InsertByte-EraseBytes-
#2192726	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25203 rss: 42Mb L: 127/800 MS: 1 EraseBytes-
#2192762	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25204 rss: 42Mb L: 6/800 MS: 1 EraseBytes-
#2192808	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25204 rss: 42Mb L: 3/800 MS: 1 EraseBytes-
#2193219	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25209 rss: 42Mb L: 41/800 MS: 1 EraseBytes-
#2193422	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25211 rss: 42Mb L: 25/800 MS: 3 InsertByte-InsertByte-EraseBytes-
#2194149	REDUCE cov: 2098 ft: 14028 corp: 3452/466Kb lim: 819 exec/s: 25220 rss: 42Mb L: 24/800 MS: 2 InsertByte-EraseBytes-
#2194372	REDUCE cov: 2098 ft: 14029 corp: 3453/466Kb lim: 819 exec/s: 25222 rss: 42Mb L: 420/800 MS: 3 CopyPart-CopyPart-CMP- DE: "\000\000\000\000\000\000\000\205"-
#2194668	REDUCE cov: 2098 ft: 14029 corp: 3453/466Kb lim: 819 exec/s: 25226 rss: 42Mb L: 53/800 MS: 1 EraseBytes-
#2194959	REDUCE cov: 2098 ft: 14029 corp: 3453/466Kb lim: 819 exec/s: 25229 rss: 42Mb L: 55/800 MS: 1 EraseBytes-
#2195646	NEW    cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25237 rss: 42Mb L: 782/800 MS: 2 InsertByte-CopyPart-
#2195892	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25240 rss: 42Mb L: 14/800 MS: 1 EraseBytes-
#2196163	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25243 rss: 42Mb L: 21/800 MS: 1 EraseBytes-
#2196810	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25250 rss: 42Mb L: 144/800 MS: 2 ShuffleBytes-EraseBytes-
#2196946	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25252 rss: 42Mb L: 55/800 MS: 1 EraseBytes-
#2197042	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25253 rss: 42Mb L: 108/800 MS: 1 EraseBytes-
#2197255	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25255 rss: 42Mb L: 194/800 MS: 3 InsertRepeatedBytes-CMP-EraseBytes- DE: "1.1.3.4"-

thread '<unnamed>' (5127) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5127== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 4 ChangeByte-CopyPart-CopyPart-InsertRepeatedBytes-; base unit: 13fe244ce7039d0a36e6e48221be1a9b7d7cbcea
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-3564777492bc3cbe08ba065fc6e08ad65f82bcbc

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-3564777492bc3cbe08ba065fc6e08ad65f82bcbc

Output of `std::fmt::Debug`:

	[49, 50, 55, 46, 48, 46, 48, 46, 49, 32, 32, 32, 32, 45, 45, 0, 42, 45, 45, 45, 45, 45, 45, 44, 45, 45, 46, 49, 32, 45, 45, 45, 45, 45, 44, 45, 63, 46, 49, 32, 120, 110, 45, 45, 102, 65, 97, 65, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 65, 65, 65, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 65, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 65, 65, 65, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 0, 44, 0, 0, 0, 0, 0, 0, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 50, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 50, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 101, 115, 116, 10]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-3564777492bc3cbe08ba065fc6e08ad65f82bcbc

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-3564777492bc3cbe08ba065fc6e08ad65f82bcbc

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.fWryBeyLR7 corpus/dns_hosts_parse`
```
reasons:
```
17300-#2197042	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25253 rss: 42Mb L: 108/800 MS: 1 EraseBytes-
17301-#2197255	REDUCE cov: 2098 ft: 14030 corp: 3454/467Kb lim: 819 exec/s: 25255 rss: 42Mb L: 194/800 MS: 3 InsertRepeatedBytes-CMP-EraseBytes- DE: "1.1.3.4"-
17302-
17303:thread '<unnamed>' (5127) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
17304-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
17305-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
17306-==5127== ERROR: libFuzzer: deadly signal
17307-NOTE: libFuzzer has rudimentary signal handlers.
17308-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
17309-SUMMARY: libFuzzer: deadly signal
17310-MS: 4 ChangeByte-CopyPart-CopyPart-InsertRepeatedBytes-; base unit: 13fe244ce7039d0a36e6e48221be1a9b7d7cbcea
17311-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-3564777492bc3cbe08ba065fc6e08ad65f82bcbc
17312-
17313-────────────────────────────────────────────────────────────────────────────────
17314-
17315-Failing input:
17316-
17317-	artifacts/dns_hosts_parse/crash-3564777492bc3cbe08ba065fc6e08ad65f82bcbc
17318-
17319-Output of `std::fmt::Debug`:
17320-
17321-	[49, 50, 55, 46, 48, 46, 48, 46, 49, 32, 32, 32, 32, 45, 45, 0, 42, 45, 45, 45, 45, 45, 45, 44, 45, 45, 46, 49, 32, 45, 45, 45, 45, 45, 44, 45, 63, 46, 49, 32, 120, 110, 45, 45, 102, 65, 97, 65, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 65, 65, 65, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 65, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 65, 65, 65, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 0, 44, 0, 0, 0, 0, 0, 0, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 50, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 86, 67, 67, 67, 67, 67, 50, 67, 67, 67, 65, 65, 65, 0, 0, 0, 0, 194, 179, 51, 116, 101, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 93, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 45, 45, 45, 116, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 67, 101, 115, 116, 10]
17322-
17323-Reproduce with:
17324-
17325-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-3564777492bc3cbe08ba065fc6e08ad65f82bcbc
17326-
17327-Minimize test case with:
17328-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.awWxewNPny corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#850057	REDUCE cov: 44 ft: 64 corp: 24/601b lim: 4096 exec/s: 0 rss: 42Mb L: 55/99 MS: 5 ChangeBit-ShuffleBytes-InsertByte-CMP-EraseBytes- DE: "\377\377"-
#892417	REDUCE cov: 44 ft: 64 corp: 24/598b lim: 4096 exec/s: 0 rss: 42Mb L: 55/99 MS: 5 ChangeBit-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-CrossOver-
#970020	REDUCE cov: 44 ft: 64 corp: 24/597b lim: 4096 exec/s: 0 rss: 42Mb L: 54/99 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#990730	REDUCE cov: 44 ft: 64 corp: 24/595b lim: 4096 exec/s: 0 rss: 42Mb L: 31/99 MS: 5 ChangeBit-ChangeBinInt-CopyPart-CopyPart-EraseBytes-
#1127473	REDUCE cov: 44 ft: 64 corp: 24/589b lim: 4096 exec/s: 0 rss: 42Mb L: 25/99 MS: 3 InsertByte-CrossOver-EraseBytes-
#1166016	REDUCE cov: 44 ft: 64 corp: 24/588b lim: 4096 exec/s: 0 rss: 42Mb L: 18/99 MS: 3 ShuffleBytes-CrossOver-EraseBytes-
#1223165	REDUCE cov: 44 ft: 64 corp: 24/587b lim: 4096 exec/s: 0 rss: 42Mb L: 98/98 MS: 4 PersAutoDict-CrossOver-EraseBytes-InsertByte- DE: "\001\000\000\000\000\000\000\033"-
#1230903	REDUCE cov: 44 ft: 64 corp: 24/586b lim: 4096 exec/s: 0 rss: 42Mb L: 23/98 MS: 3 InsertByte-ShuffleBytes-EraseBytes-
#1237219	REDUCE cov: 44 ft: 64 corp: 24/584b lim: 4096 exec/s: 0 rss: 42Mb L: 96/96 MS: 1 EraseBytes-
#1379295	REDUCE cov: 44 ft: 64 corp: 24/583b lim: 4096 exec/s: 0 rss: 42Mb L: 95/95 MS: 1 EraseBytes-
#1454575	REDUCE cov: 44 ft: 64 corp: 24/582b lim: 4096 exec/s: 0 rss: 42Mb L: 24/95 MS: 5 EraseBytes-CMP-PersAutoDict-CopyPart-InsertByte- DE: "\001\000\000\000"-"\000\000\000\000"-
#1572412	REDUCE cov: 44 ft: 64 corp: 24/581b lim: 4096 exec/s: 0 rss: 42Mb L: 17/95 MS: 2 CMP-EraseBytes- DE: "\001\000\000\000\000\000\000\001"-
#1715684	REDUCE cov: 44 ft: 64 corp: 24/580b lim: 4096 exec/s: 0 rss: 42Mb L: 34/95 MS: 2 EraseBytes-ChangeBinInt-
#1773360	REDUCE cov: 44 ft: 64 corp: 24/579b lim: 4096 exec/s: 1773360 rss: 42Mb L: 53/95 MS: 1 EraseBytes-
#1785822	REDUCE cov: 44 ft: 64 corp: 24/578b lim: 4096 exec/s: 1785822 rss: 42Mb L: 52/95 MS: 2 CopyPart-EraseBytes-
#1947520	REDUCE cov: 44 ft: 64 corp: 24/577b lim: 4096 exec/s: 1947520 rss: 42Mb L: 33/95 MS: 3 ShuffleBytes-CopyPart-EraseBytes-
#1956311	REDUCE cov: 44 ft: 64 corp: 24/576b lim: 4096 exec/s: 1956311 rss: 42Mb L: 32/95 MS: 1 EraseBytes-
#2101694	REDUCE cov: 44 ft: 64 corp: 24/575b lim: 4096 exec/s: 2101694 rss: 42Mb L: 54/95 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#2133406	REDUCE cov: 44 ft: 64 corp: 24/574b lim: 4096 exec/s: 2133406 rss: 42Mb L: 23/95 MS: 2 CrossOver-EraseBytes-
#2150670	REDUCE cov: 44 ft: 64 corp: 24/573b lim: 4096 exec/s: 2150670 rss: 42Mb L: 94/95 MS: 4 InsertByte-ChangeBit-InsertRepeatedBytes-EraseBytes-
#2158318	REDUCE cov: 44 ft: 64 corp: 24/570b lim: 4096 exec/s: 2158318 rss: 42Mb L: 91/95 MS: 3 InsertByte-CopyPart-EraseBytes-
#2161774	REDUCE cov: 44 ft: 64 corp: 24/569b lim: 4096 exec/s: 2161774 rss: 42Mb L: 90/95 MS: 1 EraseBytes-
#2162770	REDUCE cov: 44 ft: 64 corp: 24/565b lim: 4096 exec/s: 2162770 rss: 42Mb L: 86/95 MS: 1 EraseBytes-
#2232682	REDUCE cov: 44 ft: 64 corp: 24/563b lim: 4096 exec/s: 2232682 rss: 42Mb L: 52/95 MS: 2 CrossOver-EraseBytes-
#2232733	REDUCE cov: 44 ft: 64 corp: 24/560b lim: 4096 exec/s: 2232733 rss: 42Mb L: 49/95 MS: 1 EraseBytes-
#2246454	REDUCE cov: 44 ft: 64 corp: 24/559b lim: 4096 exec/s: 2246454 rss: 42Mb L: 48/95 MS: 1 EraseBytes-
#2259065	REDUCE cov: 44 ft: 64 corp: 24/558b lim: 4096 exec/s: 2259065 rss: 42Mb L: 47/95 MS: 1 EraseBytes-
#2276325	REDUCE cov: 44 ft: 64 corp: 24/557b lim: 4096 exec/s: 2276325 rss: 42Mb L: 31/95 MS: 5 ChangeByte-CopyPart-EraseBytes-CopyPart-EraseBytes-
#2308231	REDUCE cov: 44 ft: 64 corp: 24/556b lim: 4096 exec/s: 2308231 rss: 42Mb L: 85/95 MS: 1 EraseBytes-
#2358883	REDUCE cov: 44 ft: 64 corp: 24/555b lim: 4096 exec/s: 2358883 rss: 42Mb L: 22/95 MS: 2 EraseBytes-ShuffleBytes-
#2360976	REDUCE cov: 44 ft: 64 corp: 24/553b lim: 4096 exec/s: 2360976 rss: 42Mb L: 45/95 MS: 3 EraseBytes-ChangeByte-CopyPart-
#2410962	REDUCE cov: 44 ft: 64 corp: 24/552b lim: 4096 exec/s: 2410962 rss: 42Mb L: 84/95 MS: 1 EraseBytes-
#2550557	REDUCE cov: 44 ft: 64 corp: 24/550b lim: 4096 exec/s: 2550557 rss: 42Mb L: 50/95 MS: 5 ShuffleBytes-EraseBytes-CrossOver-ChangeByte-InsertByte-
#2559739	REDUCE cov: 44 ft: 64 corp: 24/549b lim: 4096 exec/s: 2559739 rss: 42Mb L: 44/95 MS: 2 ChangeBit-EraseBytes-
#2697919	REDUCE cov: 44 ft: 64 corp: 24/548b lim: 4096 exec/s: 2697919 rss: 42Mb L: 83/95 MS: 5 CopyPart-ShuffleBytes-ShuffleBytes-EraseBytes-EraseBytes-
#2979546	REDUCE cov: 44 ft: 64 corp: 24/545b lim: 4096 exec/s: 2979546 rss: 42Mb L: 80/95 MS: 2 CrossOver-EraseBytes-
#3029373	REDUCE cov: 44 ft: 64 corp: 24/544b lim: 4096 exec/s: 3029373 rss: 42Mb L: 79/95 MS: 2 ShuffleBytes-EraseBytes-
#3224816	REDUCE cov: 44 ft: 64 corp: 24/543b lim: 4096 exec/s: 3224816 rss: 42Mb L: 21/95 MS: 3 ChangeByte-CMP-EraseBytes- DE: "\001\000"-
#3558857	REDUCE cov: 44 ft: 64 corp: 24/542b lim: 4096 exec/s: 1779428 rss: 42Mb L: 28/95 MS: 2 EraseBytes-CrossOver-
#3597750	REDUCE cov: 44 ft: 64 corp: 24/541b lim: 4096 exec/s: 1798875 rss: 42Mb L: 30/95 MS: 3 EraseBytes-InsertByte-CrossOver-
#3614628	REDUCE cov: 44 ft: 64 corp: 24/540b lim: 4096 exec/s: 1807314 rss: 42Mb L: 78/95 MS: 3 ShuffleBytes-InsertByte-EraseBytes-
#3688551	REDUCE cov: 44 ft: 64 corp: 24/539b lim: 4096 exec/s: 1844275 rss: 42Mb L: 94/94 MS: 3 ChangeByte-CrossOver-EraseBytes-
#3690562	REDUCE cov: 44 ft: 64 corp: 24/536b lim: 4096 exec/s: 1845281 rss: 42Mb L: 91/91 MS: 1 EraseBytes-
#3693013	REDUCE cov: 44 ft: 64 corp: 24/534b lim: 4096 exec/s: 1846506 rss: 42Mb L: 89/89 MS: 1 EraseBytes-
#3730866	REDUCE cov: 44 ft: 64 corp: 24/532b lim: 4096 exec/s: 1865433 rss: 42Mb L: 87/87 MS: 3 CopyPart-ShuffleBytes-EraseBytes-
#3732449	REDUCE cov: 44 ft: 64 corp: 24/529b lim: 4096 exec/s: 1866224 rss: 42Mb L: 84/84 MS: 3 CopyPart-CrossOver-EraseBytes-
#3734525	REDUCE cov: 44 ft: 64 corp: 24/528b lim: 4096 exec/s: 1867262 rss: 42Mb L: 83/83 MS: 1 EraseBytes-
#3794854	REDUCE cov: 44 ft: 64 corp: 24/527b lim: 4096 exec/s: 1897427 rss: 42Mb L: 29/83 MS: 4 PersAutoDict-CMP-EraseBytes-InsertByte- DE: "\001\000\000\000"-"\001\000"-
#4141532	REDUCE cov: 44 ft: 64 corp: 24/526b lim: 4096 exec/s: 2070766 rss: 42Mb L: 27/83 MS: 3 EraseBytes-InsertByte-CopyPart-
#4143983	REDUCE cov: 44 ft: 64 corp: 24/525b lim: 4096 exec/s: 2071991 rss: 42Mb L: 82/82 MS: 1 EraseBytes-
#4194304	pulse  cov: 44 ft: 64 corp: 24/525b lim: 4096 exec/s: 2097152 rss: 42Mb
#4211396	REDUCE cov: 44 ft: 64 corp: 24/524b lim: 4096 exec/s: 2105698 rss: 42Mb L: 81/81 MS: 3 EraseBytes-ChangeBinInt-CrossOver-
#4301747	REDUCE cov: 44 ft: 64 corp: 24/523b lim: 4096 exec/s: 2150873 rss: 42Mb L: 80/80 MS: 1 EraseBytes-
#4484450	REDUCE cov: 44 ft: 64 corp: 24/522b lim: 4096 exec/s: 2242225 rss: 42Mb L: 49/80 MS: 3 InsertByte-EraseBytes-CopyPart-
#4862677	REDUCE cov: 44 ft: 64 corp: 24/521b lim: 4096 exec/s: 2431338 rss: 42Mb L: 79/79 MS: 2 EraseBytes-CMP- DE: "\001\000"-
#5335779	REDUCE cov: 44 ft: 64 corp: 24/519b lim: 4096 exec/s: 1778593 rss: 42Mb L: 76/79 MS: 2 EraseBytes-CrossOver-
#5782666	REDUCE cov: 44 ft: 64 corp: 24/518b lim: 4096 exec/s: 1927555 rss: 42Mb L: 78/78 MS: 2 EraseBytes-CopyPart-
#6063290	REDUCE cov: 44 ft: 64 corp: 24/517b lim: 4096 exec/s: 2021096 rss: 42Mb L: 48/78 MS: 4 CrossOver-EraseBytes-EraseBytes-EraseBytes-
#6070771	REDUCE cov: 44 ft: 64 corp: 24/516b lim: 4096 exec/s: 2023590 rss: 42Mb L: 47/78 MS: 1 EraseBytes-
#6205497	REDUCE cov: 44 ft: 64 corp: 24/515b lim: 4096 exec/s: 2068499 rss: 42Mb L: 75/78 MS: 1 EraseBytes-
#6762660	REDUCE cov: 44 ft: 64 corp: 24/514b lim: 4096 exec/s: 2254220 rss: 42Mb L: 46/78 MS: 3 PersAutoDict-ChangeByte-EraseBytes- DE: "\001\000\000\000"-
#7369428	REDUCE cov: 44 ft: 64 corp: 24/513b lim: 4096 exec/s: 1842357 rss: 42Mb L: 77/77 MS: 3 ChangeByte-EraseBytes-CopyPart-
#8388608	pulse  cov: 44 ft: 64 corp: 24/513b lim: 4096 exec/s: 2097152 rss: 42Mb
#9436816	REDUCE cov: 44 ft: 64 corp: 24/512b lim: 4096 exec/s: 1887363 rss: 42Mb L: 45/77 MS: 3 EraseBytes-CrossOver-EraseBytes-
#16777216	pulse  cov: 44 ft: 64 corp: 24/512b lim: 4096 exec/s: 1864135 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 24/512b lim: 4096 exec/s: 1766022 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/512b lim: 4096 exec/s: 1766022 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/512b lim: 4096 exec/s: 1766022 rss: 42Mb
#211215981	DONE   cov: 44 ft: 64 corp: 24/512b lim: 4096 exec/s: 1745586 rss: 42Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 2522504
"\001\000\000\000\000\000\000\033" # Uses: 2415720
"\001\000\000\000\000\000\000\005" # Uses: 2416682
"\377\377\377\377" # Uses: 2481265
"\000\000\000\000" # Uses: 2480951
"\001\000\000\000" # Uses: 2455916
"\001\000\000\000\000\000\000\001" # Uses: 2387771
"\001\000" # Uses: 2467229
###### End of recommended dictionary. ######
Done 211215981 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.awWxewNPny corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.ORk7h5AIPd corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#39959433	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 350521 rss: 43Mb L: 58/2797 MS: 1 EraseBytes-
#40458791	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 351815 rss: 43Mb L: 1327/2797 MS: 3 EraseBytes-ChangeByte-InsertRepeatedBytes-
#40635455	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 350305 rss: 43Mb L: 114/2797 MS: 4 ChangeBit-EraseBytes-CopyPart-InsertByte-
#40686046	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 350741 rss: 43Mb L: 56/2797 MS: 1 EraseBytes-
#41004493	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 350465 rss: 43Mb L: 39/2797 MS: 2 EraseBytes-CopyPart-
#41105786	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 351331 rss: 43Mb L: 53/2797 MS: 3 PersAutoDict-CopyPart-EraseBytes- DE: "\001\371"-
#41487132	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 351585 rss: 43Mb L: 2795/2797 MS: 1 EraseBytes-
#41630869	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 349839 rss: 43Mb L: 229/2797 MS: 2 EraseBytes-CrossOver-
#41959638	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 349663 rss: 43Mb L: 79/2797 MS: 4 CrossOver-EraseBytes-ChangeBit-PersAutoDict- DE: ".\000\000\000\000\000\000\000"-
#42080299	REDUCE cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 350669 rss: 43Mb L: 223/2797 MS: 1 EraseBytes-
#42278259	DONE   cov: 247 ft: 691 corp: 125/24Kb lim: 4096 exec/s: 349407 rss: 43Mb
###### Recommended dictionary. ######
"\022\000\000\000\000\000\000\000" # Uses: 65392
"\000\000" # Uses: 65748
"\000\000\000\000" # Uses: 65478
"\001\000\000\000\000\000\000\023" # Uses: 65784
"\377\377\377\377\377\377\377\000" # Uses: 65011
"\004name\004|\240st\000\000\034\000\001" # Uses: 65555
"\377\377\377\377\377\377\377\003" # Uses: 65682
"\260\001\000\000\000\000\000\000" # Uses: 65219
"\001\000\000\000\000\000\000." # Uses: 65238
"\003www\006googlg\003com\000\000\001\000\001" # Uses: 63848
"\003www\006google\003com\000\000\001\000\001" # Uses: 63917
"\377o" # Uses: 65054
"\000\000\000\000\000\000\000\035" # Uses: 65416
"\377\377\377\221" # Uses: 65287
"e\377\377\377" # Uses: 65552
"\004name\004t$st\000:\034\000\001" # Uses: 64875
"\376\377\377\377" # Uses: 65171
".\000\000\000\000\000\000\000" # Uses: 65295
"\000\000\000\253" # Uses: 65461
"\000\000\000\000\000\000\000\000" # Uses: 65360
")www\006google\003com\000\000\001\000\001" # Uses: 63667
"\003www\006?oogle\003com\000\000\001\000\001" # Uses: 63568
"\003\000\000\000\000\000\000\000" # Uses: 65525
"\375\377\377\377" # Uses: 64822
";\000\000\000" # Uses: 65388
"\003ww\260\001\000\000\000\000\000\000\003com\000\000\001\000\001" # Uses: 63768
"\376\377\377\263" # Uses: 64850
"\035\000\000\000\000\000\000\000" # Uses: 65799
"\003\000\000\000\003www\006g;\000\000\000e\003com\000\000\001\000\001" # Uses: 62620
"\377\377\000w\006googla\003com\000\000\001\000" # Uses: 63906
"\000\004" # Uses: 65827
"\377\377\377\377\377\377\377!" # Uses: 64193
"\001\000\000\000\000\000\000\000" # Uses: 65032
"\001\371" # Uses: 64594
"G\000\000\000" # Uses: 64877
"\003\000\000\000\003www\006gokgle\003\233om\000\000\001\000\001" # Uses: 62636
"\011\000" # Uses: 64971
"\000\000\000\357" # Uses: 64977
"\"\000" # Uses: 64836
"\001g" # Uses: 64629
"\323\000\000\000\000\000\000\000" # Uses: 64148
"$\000\000\000\000\000\000\000" # Uses: 64027
"\001\000\000m" # Uses: 63429
"\003www\006google\003mco\000\000\001\000\001" # Uses: 60798
"\377\377\377\377\377\377\377\012" # Uses: 61891
"\003www\006googre\003com\000\000\001\000\001" # Uses: 59923
"\000\000\000\000\000\000\000\014" # Uses: 61885
"\002\000\000\000" # Uses: 61279
"\377\377\377\372" # Uses: 59428
"S\000\000\000" # Uses: 59226
"\003\000\000\000\003gle\003\001\001\000\003\000\000\000\003www\006gokgle\003c\001\000\000\000\000\000\001" # Uses: 55437
"\037\000\000\000\000\000\000\000" # Uses: 56535
"\001\000\000\000\000\000\260\003" # Uses: 56464
"\000\000\000\000\000\000\000\002" # Uses: 49896
"\225\377\377\377" # Uses: 49187
"\002\000\000\000\000\000\000\000" # Uses: 48134
"\000www\006google\003com\000\000\001\000\001\300\014\000\005" # Uses: 44701
"\000www\006google\003^om\000\000\001\000\001\300\014\000\005\000\001\000\001M\023\000\010" # Uses: 43023
"\015\000\000\000\000\000\000\000" # Uses: 44878
"o\000\000\000" # Uses: 44844
"K\000" # Uses: 40623
"\377b" # Uses: 39336
"\020\000\000\000\000\000\000\000" # Uses: 27481
"\000:" # Uses: 26330
"\001\000\000\000" # Uses: 25465
"\000\000\000\000\000\000\001\026" # Uses: 21703
###### End of recommended dictionary. ######
Done 42278259 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.ORk7h5AIPd corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.ioTTujfrNS corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#7538119	REDUCE cov: 101 ft: 291 corp: 64/1357b lim: 4096 exec/s: 1507623 rss: 43Mb L: 137/137 MS: 1 EraseBytes-
#7600785	REDUCE cov: 101 ft: 291 corp: 64/1345b lim: 4096 exec/s: 1520157 rss: 43Mb L: 125/132 MS: 1 EraseBytes-
#7613121	REDUCE cov: 101 ft: 292 corp: 65/1513b lim: 4096 exec/s: 1522624 rss: 43Mb L: 168/168 MS: 1 CopyPart-
#7620172	REDUCE cov: 101 ft: 292 corp: 65/1495b lim: 4096 exec/s: 1524034 rss: 43Mb L: 150/150 MS: 1 EraseBytes-
#7627263	REDUCE cov: 101 ft: 292 corp: 65/1461b lim: 4096 exec/s: 1525452 rss: 43Mb L: 116/132 MS: 1 EraseBytes-
#7641880	REDUCE cov: 101 ft: 292 corp: 65/1458b lim: 4096 exec/s: 1273646 rss: 43Mb L: 113/132 MS: 2 ChangeByte-EraseBytes-
#7703136	REDUCE cov: 101 ft: 292 corp: 65/1435b lim: 4096 exec/s: 1283856 rss: 43Mb L: 102/132 MS: 1 EraseBytes-
#7879452	REDUCE cov: 101 ft: 292 corp: 65/1424b lim: 4096 exec/s: 1313242 rss: 43Mb L: 102/132 MS: 1 EraseBytes-
#8059533	REDUCE cov: 101 ft: 292 corp: 65/1421b lim: 4096 exec/s: 1343255 rss: 43Mb L: 99/132 MS: 1 EraseBytes-
#8388608	pulse  cov: 101 ft: 292 corp: 65/1421b lim: 4096 exec/s: 1398101 rss: 43Mb
#8735375	REDUCE cov: 101 ft: 292 corp: 65/1419b lim: 4096 exec/s: 1455895 rss: 43Mb L: 5/132 MS: 2 CopyPart-EraseBytes-
#9006998	REDUCE cov: 101 ft: 292 corp: 65/1418b lim: 4096 exec/s: 1286714 rss: 43Mb L: 21/132 MS: 3 EraseBytes-ChangeBinInt-ChangeBit-
#9019881	REDUCE cov: 101 ft: 292 corp: 65/1415b lim: 4096 exec/s: 1288554 rss: 43Mb L: 18/132 MS: 3 CrossOver-EraseBytes-EraseBytes-
#9091985	REDUCE cov: 101 ft: 292 corp: 65/1412b lim: 4096 exec/s: 1298855 rss: 43Mb L: 15/132 MS: 4 ChangeBit-CrossOver-ChangeByte-EraseBytes-
#9101896	REDUCE cov: 101 ft: 292 corp: 65/1411b lim: 4096 exec/s: 1300270 rss: 43Mb L: 14/132 MS: 1 EraseBytes-
#9258460	REDUCE cov: 101 ft: 292 corp: 65/1410b lim: 4096 exec/s: 1322637 rss: 43Mb L: 14/132 MS: 4 EraseBytes-ChangeBinInt-ChangeBit-ShuffleBytes-
#9292963	REDUCE cov: 101 ft: 292 corp: 65/1409b lim: 4096 exec/s: 1327566 rss: 43Mb L: 101/132 MS: 3 ChangeBit-EraseBytes-CopyPart-
#9668384	REDUCE cov: 101 ft: 292 corp: 65/1407b lim: 4096 exec/s: 1381197 rss: 43Mb L: 99/132 MS: 1 EraseBytes-
#9668967	REDUCE cov: 101 ft: 292 corp: 65/1406b lim: 4096 exec/s: 1381281 rss: 43Mb L: 21/132 MS: 3 EraseBytes-PersAutoDict-CrossOver- DE: "\377\377\377\017"-
#9689408	REDUCE cov: 101 ft: 292 corp: 65/1403b lim: 4096 exec/s: 1384201 rss: 43Mb L: 18/132 MS: 1 EraseBytes-
#9996970	REDUCE cov: 101 ft: 292 corp: 65/1399b lim: 4096 exec/s: 1249621 rss: 43Mb L: 10/132 MS: 2 ShuffleBytes-EraseBytes-
#10671742	REDUCE cov: 101 ft: 292 corp: 65/1398b lim: 4096 exec/s: 1333967 rss: 43Mb L: 98/132 MS: 2 InsertRepeatedBytes-EraseBytes-
#11352079	REDUCE cov: 101 ft: 299 corp: 66/1496b lim: 4096 exec/s: 1261342 rss: 43Mb L: 98/132 MS: 1 CopyPart-
#11417861	NEW    cov: 101 ft: 301 corp: 67/1594b lim: 4096 exec/s: 1268651 rss: 43Mb L: 98/132 MS: 2 ChangeBit-ShuffleBytes-
#11452132	NEW    cov: 101 ft: 308 corp: 68/1692b lim: 4096 exec/s: 1272459 rss: 43Mb L: 98/132 MS: 1 ShuffleBytes-
#11834054	NEW    cov: 101 ft: 309 corp: 69/1790b lim: 4096 exec/s: 1314894 rss: 43Mb L: 98/132 MS: 2 ShuffleBytes-ChangeBit-
#11846256	REDUCE cov: 101 ft: 309 corp: 69/1789b lim: 4096 exec/s: 1316250 rss: 43Mb L: 6/132 MS: 2 EraseBytes-InsertByte-
#11971737	REDUCE cov: 101 ft: 309 corp: 69/1788b lim: 4096 exec/s: 1330193 rss: 43Mb L: 5/132 MS: 1 EraseBytes-
#12758142	REDUCE cov: 101 ft: 309 corp: 69/1787b lim: 4096 exec/s: 1275814 rss: 43Mb L: 9/132 MS: 5 ShuffleBytes-ChangeBinInt-PersAutoDict-EraseBytes-ShuffleBytes- DE: "\377\377\377\377\377\377\377\377"-
#13053075	REDUCE cov: 101 ft: 309 corp: 69/1786b lim: 4096 exec/s: 1305307 rss: 43Mb L: 98/132 MS: 3 ChangeBit-EraseBytes-CopyPart-
#13219166	NEW    cov: 101 ft: 311 corp: 70/1884b lim: 4096 exec/s: 1321916 rss: 43Mb L: 98/132 MS: 1 CopyPart-
#13280525	REDUCE cov: 101 ft: 311 corp: 70/1869b lim: 4096 exec/s: 1328052 rss: 43Mb L: 35/132 MS: 4 ShuffleBytes-ChangeBinInt-EraseBytes-ChangeByte-
#13773107	REDUCE cov: 101 ft: 315 corp: 71/1967b lim: 4096 exec/s: 1252100 rss: 43Mb L: 98/132 MS: 2 ChangeBinInt-CopyPart-
#14382579	REDUCE cov: 101 ft: 315 corp: 71/1966b lim: 4096 exec/s: 1307507 rss: 43Mb L: 4/132 MS: 2 ChangeBit-EraseBytes-
#14693267	REDUCE cov: 101 ft: 315 corp: 71/1965b lim: 4096 exec/s: 1335751 rss: 43Mb L: 20/132 MS: 3 ChangeBit-EraseBytes-ShuffleBytes-
#14699130	REDUCE cov: 101 ft: 315 corp: 71/1964b lim: 4096 exec/s: 1336284 rss: 43Mb L: 8/132 MS: 3 InsertByte-ChangeBit-EraseBytes-
#16777216	pulse  cov: 101 ft: 315 corp: 71/1964b lim: 4096 exec/s: 1290555 rss: 43Mb
#18553083	REDUCE cov: 101 ft: 315 corp: 71/1963b lim: 4096 exec/s: 1236872 rss: 43Mb L: 13/132 MS: 2 EraseBytes-ChangeBinInt-
#18590714	REDUCE cov: 101 ft: 315 corp: 71/1962b lim: 4096 exec/s: 1239380 rss: 43Mb L: 12/132 MS: 1 EraseBytes-
#20374378	REDUCE cov: 101 ft: 315 corp: 71/1961b lim: 4096 exec/s: 1273398 rss: 43Mb L: 7/132 MS: 4 ShuffleBytes-ChangeBinInt-EraseBytes-ChangeBinInt-
#20918008	REDUCE cov: 101 ft: 315 corp: 71/1958b lim: 4096 exec/s: 1230471 rss: 43Mb L: 15/132 MS: 5 ChangeByte-CopyPart-CopyPart-EraseBytes-CrossOver-
#20919641	REDUCE cov: 101 ft: 315 corp: 71/1956b lim: 4096 exec/s: 1230567 rss: 43Mb L: 13/132 MS: 3 InsertByte-EraseBytes-ShuffleBytes-
#20924576	REDUCE cov: 101 ft: 315 corp: 71/1953b lim: 4096 exec/s: 1230857 rss: 43Mb L: 10/132 MS: 5 EraseBytes-ChangeBit-ChangeBit-InsertByte-PersAutoDict- DE: "\000\006"-
#25749889	REDUCE cov: 101 ft: 315 corp: 71/1952b lim: 4096 exec/s: 1226185 rss: 43Mb L: 11/132 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#28560831	REDUCE cov: 101 ft: 315 corp: 71/1951b lim: 4096 exec/s: 1241775 rss: 43Mb L: 9/132 MS: 2 EraseBytes-ChangeBinInt-
#32610918	REDUCE cov: 101 ft: 315 corp: 71/1950b lim: 4096 exec/s: 1254266 rss: 43Mb L: 21/132 MS: 2 ChangeByte-EraseBytes-
#33554432	pulse  cov: 101 ft: 315 corp: 71/1950b lim: 4096 exec/s: 1242756 rss: 43Mb
#34380185	REDUCE cov: 101 ft: 315 corp: 71/1941b lim: 4096 exec/s: 1227863 rss: 43Mb L: 41/132 MS: 2 EraseBytes-ChangeByte-
#37874294	REDUCE cov: 101 ft: 315 corp: 71/1940b lim: 4096 exec/s: 1221751 rss: 43Mb L: 6/132 MS: 4 EraseBytes-ChangeBit-ChangeByte-ChangeBit-
#52752300	REDUCE cov: 101 ft: 315 corp: 71/1939b lim: 4096 exec/s: 1226797 rss: 43Mb L: 20/132 MS: 1 EraseBytes-
#57509824	REDUCE cov: 101 ft: 315 corp: 71/1938b lim: 4096 exec/s: 1223613 rss: 43Mb L: 19/132 MS: 4 EraseBytes-ChangeASCIIInt-CopyPart-CopyPart-
#65332101	REDUCE cov: 101 ft: 315 corp: 71/1937b lim: 4096 exec/s: 1209853 rss: 43Mb L: 17/132 MS: 2 ChangeBinInt-EraseBytes-
#65456942	REDUCE cov: 101 ft: 315 corp: 71/1936b lim: 4096 exec/s: 1212165 rss: 43Mb L: 16/132 MS: 1 EraseBytes-
#67108864	pulse  cov: 101 ft: 315 corp: 71/1936b lim: 4096 exec/s: 1220161 rss: 43Mb
#70165159	REDUCE cov: 101 ft: 315 corp: 71/1934b lim: 4096 exec/s: 1209744 rss: 43Mb L: 48/132 MS: 2 EraseBytes-ChangeBinInt-
#77321673	REDUCE cov: 101 ft: 315 corp: 71/1924b lim: 4096 exec/s: 1208151 rss: 43Mb L: 13/132 MS: 4 CopyPart-CrossOver-EraseBytes-ShuffleBytes-
#77606884	REDUCE cov: 101 ft: 315 corp: 71/1923b lim: 4096 exec/s: 1212607 rss: 43Mb L: 12/132 MS: 1 EraseBytes-
#77647490	REDUCE cov: 101 ft: 315 corp: 71/1921b lim: 4096 exec/s: 1213242 rss: 43Mb L: 10/132 MS: 1 EraseBytes-
#87710242	REDUCE cov: 101 ft: 315 corp: 71/1919b lim: 4096 exec/s: 1218197 rss: 43Mb L: 19/132 MS: 5 CMP-EraseBytes-CrossOver-ShuffleBytes-ChangeBit- DE: "\000\000\000\000\000\000\000\000"-
#88399792	REDUCE cov: 101 ft: 315 corp: 71/1911b lim: 4096 exec/s: 1210956 rss: 43Mb L: 14/132 MS: 3 EraseBytes-EraseBytes-ChangeBinInt-
#122654814	REDUCE cov: 101 ft: 315 corp: 71/1905b lim: 4096 exec/s: 1214404 rss: 43Mb L: 16/132 MS: 2 CrossOver-EraseBytes-
#125629588	REDUCE cov: 101 ft: 315 corp: 71/1903b lim: 4096 exec/s: 1207976 rss: 43Mb L: 20/132 MS: 4 ChangeBinInt-CrossOver-CrossOver-EraseBytes-
#134217728	pulse  cov: 101 ft: 315 corp: 71/1903b lim: 4096 exec/s: 1209168 rss: 43Mb
#142180966	REDUCE cov: 101 ft: 315 corp: 71/1901b lim: 4096 exec/s: 1215221 rss: 43Mb L: 14/132 MS: 3 ChangeBit-EraseBytes-ChangeBit-
#145662964	REDUCE cov: 101 ft: 315 corp: 71/1896b lim: 4096 exec/s: 1213858 rss: 43Mb L: 15/132 MS: 3 CrossOver-ChangeASCIIInt-EraseBytes-
#145912829	DONE   cov: 101 ft: 315 corp: 71/1896b lim: 4096 exec/s: 1205891 rss: 43Mb
###### Recommended dictionary. ######
"\377\377\377\017" # Uses: 1248191
"\377\377\377\377\377\377\377\377" # Uses: 1230793
"\000\000\000\000\000\000\000\000" # Uses: 1230782
"\003\000\000\240" # Uses: 1249080
"\007\377\377\377\377\377\377\377" # Uses: 1230951
"\013\000\000 " # Uses: 1249287
"\377\377\377\377\377\377\3770" # Uses: 1228734
"\001\000\000\000" # Uses: 1248390
"\000\006" # Uses: 1253863
"\001\000\000\000\000\000\000\000" # Uses: 1226885
"\000\000\000\000\000\000\000\014" # Uses: 1226493
###### End of recommended dictionary. ######
Done 145912829 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.ioTTujfrNS corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.vgJIbZQF0Z corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\000" # Uses: 880
"\000\000\000\000\000\000\001\240" # Uses: 831
"\\\000" # Uses: 819
"\004\000\000\000" # Uses: 838
"\001\000\000\000\000\000\000\270" # Uses: 759
"\377\377\377\377\377\377\377e" # Uses: 800
"\000\000\000\000\000\000\000Z" # Uses: 769
"\377\217" # Uses: 798
"\000\027" # Uses: 786
"\000\000\000\000\000\000\000\033" # Uses: 725
"\013\000\000\000" # Uses: 745
"\006\000\000\000" # Uses: 727
"\000." # Uses: 708
"\001\000\000\376" # Uses: 752
"\377\377\377\377\377\377\377\035" # Uses: 715
"\013\000" # Uses: 680
"\360\000\000\000\000\000\000\000" # Uses: 676
"\000\000\000\000\000\000\005\344" # Uses: 641
" \000\000\000\000\000\000\000" # Uses: 623
"\000\000\000\000\000\000\0053" # Uses: 608
"\000\000\000\000\000\000\000\003" # Uses: 660
"\377\377\377\005" # Uses: 664
"\001\010" # Uses: 602
"\360\377\377\377" # Uses: 581
"+\000" # Uses: 592
"\012\252\252\252\252\252\252\252" # Uses: 582
"\001\000\000\000\000\000\000\004" # Uses: 600
"\377\250" # Uses: 595
"\001\000\000\000\000\000\001'" # Uses: 571
"\000," # Uses: 579
"\0000\000\000\000\000\000\000" # Uses: 538
"[\000\000\000" # Uses: 485
"\001\000@\377" # Uses: 486
"\317\000\000\000\000\000\000\000" # Uses: 476
"@\000\000\000\000\000\000\000" # Uses: 439
"\006UUUUUUV" # Uses: 378
"\001\000\000\251" # Uses: 398
",\000\000\000" # Uses: 375
"\000\006" # Uses: 359
"\001\000\000\000\000\000\000\002" # Uses: 399
"\001\000\000\000\000\000\000/" # Uses: 373
"\003\000\000\000\000\000\000\200" # Uses: 354
"\016\000" # Uses: 366
"\036\000" # Uses: 341
"\001\000\000\000\000\000\002\264" # Uses: 327
"\377\377\377\023" # Uses: 351
"\020\000\000\000\000\000\000\000" # Uses: 322
"\376\377\377\377\377\377\377\017" # Uses: 328
"0\000\000\000\000\000\000\000" # Uses: 343
"\236\003\000\000\000\000\000\000" # Uses: 296
"\013\000\000\000\000\000\000\000" # Uses: 342
"\001\000\000\000\000\000\001\033" # Uses: 324
"\277\000\000\000" # Uses: 336
"\016\377\377\377\377\377\377\377" # Uses: 302
"\001\000\000R" # Uses: 318
"\377\377\377-" # Uses: 297
"\377\377\377\034" # Uses: 280
"B\000\000\000\000\000\000\000" # Uses: 253
"\000\000\000\000\000\000\000*" # Uses: 296
"\377\217\373\377" # Uses: 277
"X\000\000\000" # Uses: 218
"\006\000\000\000\000\000\000\000" # Uses: 216
"\000\000\000\000\000\000\0022" # Uses: 181
"\000\033" # Uses: 173
"\177\000\000\000\000\000\000\001" # Uses: 159
"\017\377\377\377\377\377\377\377" # Uses: 134
"&\000\000\000" # Uses: 147
"\010\000\000\000\000\000\000\000" # Uses: 110
"\027\000\000\000" # Uses: 102
"\000\360" # Uses: 71
"\014\000\000\000" # Uses: 75
"\251\252\252\252\252\252\252\002" # Uses: 48
"\001\000\000\000\000\000\000\010" # Uses: 65
"\001)" # Uses: 48
"\001\000\000\000\000\000\000\006" # Uses: 35
"N\000" # Uses: 43
"T\000\000\000" # Uses: 5
"\025\000\000\000" # Uses: 7
###### End of recommended dictionary. ######
Done 1806861 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.vgJIbZQF0Z corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.KkEb3ASMB2 corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\0000\000" # Uses: 223
"\006\006\006'\006\006" # Uses: 220
"\017\000\000\000" # Uses: 215
"\221\021\021\021\021\021\021\021\021\021\021\021\021\021\021\021\021" # Uses: 212
"\377\377\377\377\377\377\377\302" # Uses: 220
"\000\377\004\001\004\000\005E" # Uses: 177
"\377\377\377," # Uses: 198
"\006\004\006\006\006\006" # Uses: 227
"\252\306\000\000\000\000\000\000" # Uses: 190
"\013\000" # Uses: 201
"\006\006\006\006\006\002" # Uses: 212
"\025\000\000\000\000\000\000\000" # Uses: 178
"\354\000\000\000\000\000\000\000" # Uses: 173
"\006\002\006\006\006\006" # Uses: 213
"=\006\006\006\006\006" # Uses: 191
"\377\032" # Uses: 178
"\000\000\000\000\000\000\000\020" # Uses: 192
"\027\027\027\027\027\027\027\027\027\027\027\027\027\027\027\027\027\027\027\006\006\006\006" # Uses: 175
"\001\000\000\000\000\000\000\020" # Uses: 147
"\006\006\006\006\006\021" # Uses: 180
"\021\000\000\000\000\000\000\000" # Uses: 165
"\376\262\214\207" # Uses: 170
"\021\021\030\000\000\000\021\000\000\000\000\000\000\000\033\000\000" # Uses: 161
"&\006\006%\006\006" # Uses: 165
"\377\177" # Uses: 154
"\000\017" # Uses: 184
"\254\000" # Uses: 160
"\251\252\252\252\252\252\252\002" # Uses: 161
"\000\000\000\177" # Uses: 155
"&\006\006\006\006\006" # Uses: 177
"\010\000\000\000\000\000\000\000" # Uses: 138
"\003\000\000\000" # Uses: 160
"\023\000\000\000\000\000\000\000" # Uses: 153
"\377\377\377\377\377\377\377\022" # Uses: 129
"\000\000\000\000\000\000\001\030" # Uses: 153
"\006\006\006\\\006\006" # Uses: 153
"\006\006\002\006c=" # Uses: 133
"\021\000\000\000\000\001\000\000\000\011\000\000\000\000\000\000\000" # Uses: 132
"<\000" # Uses: 163
"\001\000\000\000\000\000\000\001" # Uses: 147
"\006\006'\006\006\006" # Uses: 128
"\021\021\021\021\000\000\000\000\001\000\000\000\011\021\000\000\000" # Uses: 141
"\021\021\021\021\021\021\021\021\0212\021\021\021\021\021\021\021" # Uses: 123
"\000\021\021\021\021\000\000\000\000\000\000\000\000\000\000\000\000" # Uses: 121
"F\000\000\000" # Uses: 104
"\022\000" # Uses: 104
"\000\000\000\000\000\000\000\011" # Uses: 126
"\006\006&\006\006%" # Uses: 116
"\000\000\000\000\000\000\000\"" # Uses: 90
"\006\006\0060\006\006" # Uses: 91
"\012\012\012\012\012\012\012\000\000\006" # Uses: 106
"\021\021\377\377\377\377\013\000\000\000\377\377\377\377\377\013\000" # Uses: 70
"\000\000\000?" # Uses: 91
"\177\000\000\000" # Uses: 94
"\377\377\377h" # Uses: 85
"\000\000\000\010" # Uses: 86
"\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\027\027\027\027\027" # Uses: 102
"\377\377\377\377\377\377\377S" # Uses: 64
"\001\252\252\252\252\252\252\252" # Uses: 85
"d\006\006\006\006\006\006\006\006\006\006\006\006=\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006\006'\006\006\006\006\006\006\006\006\006" # Uses: 67
"\001\000\000\000\000\000\0000" # Uses: 68
"\000\000\000\000\000\000\014\000" # Uses: 68
" \000\000\000\000\000\000\000" # Uses: 59
"\003\252\252\252\252\252\252\252" # Uses: 71
"\377\377\377S" # Uses: 71
"\001\246" # Uses: 70
"\012\012\012\012z\012\012\012\012\012" # Uses: 47
"\021\353\356\021\010\021\021\021\021\021\021\021\021\021\021\021\021" # Uses: 49
"\006\006\006\006\006$" # Uses: 47
"\027\000\000\000\000\000\000" # Uses: 33
"\001\001\000\000" # Uses: 12
"\377\377\377\377\377\377\377\016" # Uses: 17
"\006=\006\006\006\006" # Uses: 19
"\0002" # Uses: 11
"\006\006\006\006\006\\" # Uses: 5
"\006UUUUUUU" # Uses: 6
"\002\000\000\000" # Uses: 5
"D\000\000\000\000\000\000\000" # Uses: 2
###### End of recommended dictionary. ######
Done 1597832 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.KkEb3ASMB2 corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.mq1cJMhIec corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\002" # Uses: 1012
"\001\000\000\000\000\0006\354" # Uses: 999
"\000\000\000\000\000\000\000\020" # Uses: 993
"c\001\000\000" # Uses: 991
"\000\011" # Uses: 1009
"\001\000\000\004" # Uses: 964
"\011\252\252\252\252\252\252\252" # Uses: 1039
"\002U" # Uses: 992
"\000\000\000\000\000\000\000}" # Uses: 942
"\377\377\003\001" # Uses: 956
"\007\000" # Uses: 996
"\263\000\000\000\000\000\000\000" # Uses: 1021
"\023\000\000\000\000\000\000\000" # Uses: 966
"\253\000\000\000\000\000\000\000" # Uses: 1007
"\375\002\000\000" # Uses: 968
"\001\000\000\000\000\000\000\010" # Uses: 933
"\377&\377&" # Uses: 950
"\000\000\000\000\000\000\000\002" # Uses: 881
"\377\377\0012" # Uses: 934
"\003\000\000\000" # Uses: 871
"\000\000\000\005" # Uses: 910
"\377\377\377\377" # Uses: 891
"\270i\016\000" # Uses: 870
"\377\377\377\377\377\377\377\256" # Uses: 884
"\001\000\000\000\000\000\000\000" # Uses: 857
"\000\000\000\001" # Uses: 857
"\306n\000\000" # Uses: 896
"\206\000\000\000\000\000\000\000" # Uses: 819
"\001\000\000\011" # Uses: 720
"\002\000" # Uses: 791
"\001\363" # Uses: 754
"\377\377\002\023" # Uses: 772
"&\001\000\000\000\000\000\000" # Uses: 794
"\000\000\000\000\000\000\003\352" # Uses: 773
"*\000\000\000\000\000\000\000" # Uses: 712
"\001\000\000\000\000\000\000\006" # Uses: 745
"\016\377\377\377\377\377\377\377" # Uses: 723
"\345\037\000\000" # Uses: 702
"\272\006" # Uses: 744
"\300\376x\000" # Uses: 761
"M\000\000\000\000\000\000\000" # Uses: 695
"\377\377\377\377\377\377\377\031" # Uses: 692
"\010\355" # Uses: 602
"\313\003\000\000" # Uses: 630
"\375\002\000\000\000\000\000\000" # Uses: 582
"\022\000\000\000\000\000\000\000" # Uses: 596
"\001\000\000\001" # Uses: 548
"S\001\000\000\000\000\000\000" # Uses: 542
"\374\000\000\000\000\000\000\000" # Uses: 499
"\321\000\000\000\000\000\000\000" # Uses: 490
"\377\377\377\377\377\377\377\260" # Uses: 472
"\377oa." # Uses: 510
"\344\201\000\000" # Uses: 379
"\011\344" # Uses: 435
"\000\000\000\000\000\000\006*" # Uses: 336
"o\377\377\000" # Uses: 352
"\377\010" # Uses: 355
"\001\002\000\000\000\000\000\000" # Uses: 349
"\001\000\000\003" # Uses: 307
"\001\000\000\000\000\000\002\010" # Uses: 295
"\000\000\0034" # Uses: 286
"y\000\000\000\000\000\000\000" # Uses: 270
"\002\334" # Uses: 302
"\000\000\367\251" # Uses: 275
"\377\377\377\377\377\377\002\000" # Uses: 247
"\000\256" # Uses: 229
"\001\000\000\000" # Uses: 268
"\001\010\376F" # Uses: 221
"\000\000\000\000\000\000\002\271" # Uses: 194
"\361\001\000\000" # Uses: 175
"\377\253\377U" # Uses: 158
"\001\000\000\000\000\000\000\002" # Uses: 126
"\000\005\001\355" # Uses: 113
"\000\000\000\000\000\000\000<" # Uses: 129
"\002\001\000\000\000\000\000\000" # Uses: 91
"\000\000\000\000\000\000\005h" # Uses: 84
"\366\222" # Uses: 71
"%\001\000\000\000\000\000\000" # Uses: 40
###### End of recommended dictionary. ######
Done 2017477 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.mq1cJMhIec corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.iMtUkgOyGT corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\013" # Uses: 468
"\000\000\002l" # Uses: 455
"\011\000\000\000\000\000\000\000" # Uses: 431
"\377\377\377\377\377\377\377F" # Uses: 467
"\000\000\000\000\000\000\000\254" # Uses: 456
"\001\000\000\007" # Uses: 449
"\377\377\377\377\377\377\377\017" # Uses: 435
"\000\000\000\000\000\000\000\011" # Uses: 425
"\033\031\000\000" # Uses: 446
"\377\264" # Uses: 426
"\001\000\000\000\000\000\007\317" # Uses: 401
"\000\000\000\000\000\000\000\002" # Uses: 356
"6\000\000\000\000\000\000\000" # Uses: 395
"\001\000\000\000\000\000\000#" # Uses: 349
"\210\007\000\000" # Uses: 333
"\001\000\000\000\000\000\000n" # Uses: 334
"5\000" # Uses: 336
"j\000\000\000\000\000\000\000" # Uses: 351
"\012\000\000\000\000\000\000\000" # Uses: 356
"\000\000\000\000\000\000\000'" # Uses: 341
"\003\374" # Uses: 359
"\026\007" # Uses: 365
"UnknownFramePayload 8" # Uses: 300
"A\000\000\000" # Uses: 326
"\000\000\003\277" # Uses: 282
"\377\377\000\273" # Uses: 297
"\267\000" # Uses: 285
"\011\000\000\000" # Uses: 309
"\001\000\000\000\000\000\000\007" # Uses: 277
"\377\377\004\230" # Uses: 285
"\007\027" # Uses: 312
"\033\000\000\000\000\000\000\000" # Uses: 288
"\003\226" # Uses: 292
"\377\377\377\026" # Uses: 298
"\367\000\000\000" # Uses: 251
"UnknownFramePayload 1" # Uses: 274
"7\004\000\000" # Uses: 222
"\021\000\000\000\000\000\000\000" # Uses: 260
"c\000\000\000\000\000\000\000" # Uses: 223
"\377\377\377\377\377\377\377r" # Uses: 227
"\033\007" # Uses: 233
"\007\233" # Uses: 251
"?\000\000\000\000\000\000\000" # Uses: 226
"\377\377\006\022" # Uses: 202
"\371<" # Uses: 229
"\200\377\027\177" # Uses: 195
"\377\377\377\005" # Uses: 204
"STH\000" # Uses: 171
"\000\"" # Uses: 173
"\001\000\000A" # Uses: 180
"\010\036" # Uses: 158
"\000\024" # Uses: 171
"\377\377\377\377\377\377\377\211" # Uses: 180
"\273\002\000\000" # Uses: 143
"\377\377\377\377\377\377\377=" # Uses: 153
"J\000\000\000\000\000\000\000" # Uses: 144
"\001\000\000\000\000\000\000\017" # Uses: 155
"\001\000\000\000\000\000\001\030" # Uses: 147
"\377\377\377\003" # Uses: 139
"\377\377\001\332" # Uses: 140
"\001\000\000\376" # Uses: 115
"5]\235\274\263)\000\000" # Uses: 110
"\360\006\000\000" # Uses: 125
"\010\000\000\000\000\000\000\000" # Uses: 93
"\000\000\000\005" # Uses: 99
"\376\377\377\377\377\377\377\377" # Uses: 79
"(\000\000\000\000\000\000\000" # Uses: 41
"\377\377\377\377\377\377\001G" # Uses: 52
"\254\007" # Uses: 42
"\005\336" # Uses: 40
"\001\003" # Uses: 32
"\000\000\000\000\000\000\000\004" # Uses: 46
"\000\000\000\000\000\000\005P" # Uses: 18
"L\000\000\000\000\000\000\000" # Uses: 21
"\001\000\000\000\000\000\014/" # Uses: 9
"\347\000\000\000" # Uses: 16
"\377\377\377\377\377\377\000%" # Uses: 13
"7p" # Uses: 4
###### End of recommended dictionary. ######
Done 3208228 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.iMtUkgOyGT corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.5A5aTMd3By corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#19629873	REDUCE cov: 134 ft: 574 corp: 146/12797b lim: 4096 exec/s: 176845 rss: 43Mb L: 53/1600 MS: 5 CrossOver-CopyPart-CrossOver-CopyPart-EraseBytes-
#19646103	REDUCE cov: 134 ft: 574 corp: 146/12796b lim: 4096 exec/s: 176991 rss: 43Mb L: 16/1600 MS: 5 ShuffleBytes-InsertByte-EraseBytes-ChangeByte-ShuffleBytes-
#19647702	REDUCE cov: 134 ft: 574 corp: 146/12788b lim: 4096 exec/s: 177006 rss: 43Mb L: 214/1600 MS: 4 PersAutoDict-ChangeByte-ChangeBit-EraseBytes- DE: "\000\000\0001"-
#19663666	REDUCE cov: 134 ft: 574 corp: 146/12787b lim: 4096 exec/s: 177150 rss: 43Mb L: 75/1600 MS: 4 ChangeBit-ChangeBit-ChangeASCIIInt-EraseBytes-
#19697437	REDUCE cov: 134 ft: 574 corp: 146/12785b lim: 4096 exec/s: 177454 rss: 43Mb L: 51/1600 MS: 1 EraseBytes-
#19699364	REDUCE cov: 134 ft: 574 corp: 146/12784b lim: 4096 exec/s: 177471 rss: 43Mb L: 50/1600 MS: 2 ShuffleBytes-EraseBytes-
#19800020	REDUCE cov: 134 ft: 574 corp: 146/12775b lim: 4096 exec/s: 176785 rss: 43Mb L: 1044/1600 MS: 1 EraseBytes-
#20335691	REDUCE cov: 134 ft: 574 corp: 146/12772b lim: 4096 exec/s: 176832 rss: 43Mb L: 47/1600 MS: 1 EraseBytes-
#20618129	REDUCE cov: 134 ft: 574 corp: 146/12769b lim: 4096 exec/s: 177742 rss: 43Mb L: 48/1600 MS: 3 ChangeBit-CrossOver-EraseBytes-
#20664619	REDUCE cov: 134 ft: 574 corp: 146/12762b lim: 4096 exec/s: 178143 rss: 43Mb L: 279/1600 MS: 5 ChangeByte-ChangeASCIIInt-EraseBytes-ChangeByte-CrossOver-
#21043446	REDUCE cov: 134 ft: 574 corp: 146/12761b lim: 4096 exec/s: 178334 rss: 43Mb L: 46/1600 MS: 2 CopyPart-EraseBytes-
#21050012	REDUCE cov: 134 ft: 574 corp: 146/12759b lim: 4096 exec/s: 178389 rss: 43Mb L: 44/1600 MS: 1 EraseBytes-
#21141815	REDUCE cov: 134 ft: 574 corp: 146/12756b lim: 4096 exec/s: 177662 rss: 43Mb L: 263/1600 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#21164702	REDUCE cov: 134 ft: 574 corp: 146/12754b lim: 4096 exec/s: 177854 rss: 43Mb L: 73/1600 MS: 2 ChangeASCIIInt-EraseBytes-
#21173113	REDUCE cov: 134 ft: 574 corp: 146/12753b lim: 4096 exec/s: 177925 rss: 43Mb L: 43/1600 MS: 1 EraseBytes-
#21228159	REDUCE cov: 134 ft: 574 corp: 146/12752b lim: 4096 exec/s: 178387 rss: 43Mb L: 42/1600 MS: 1 EraseBytes-
#21298630	REDUCE cov: 134 ft: 574 corp: 146/12750b lim: 4096 exec/s: 178980 rss: 43Mb L: 277/1600 MS: 1 EraseBytes-
#21307931	REDUCE cov: 134 ft: 574 corp: 146/12749b lim: 4096 exec/s: 179058 rss: 43Mb L: 203/1600 MS: 1 EraseBytes-
#21396552	REDUCE cov: 134 ft: 574 corp: 146/12744b lim: 4096 exec/s: 178304 rss: 43Mb L: 209/1600 MS: 1 EraseBytes-
#21448729	REDUCE cov: 134 ft: 574 corp: 146/12743b lim: 4096 exec/s: 178739 rss: 43Mb L: 47/1600 MS: 2 CopyPart-EraseBytes-
#21546644	DONE   cov: 134 ft: 574 corp: 146/12743b lim: 4096 exec/s: 178071 rss: 43Mb
###### Recommended dictionary. ######
"\013\000\000\000" # Uses: 37657
"\377\377\377\377\377\377\377\006" # Uses: 35061
"\000\000\000\000\000\000\000\000" # Uses: 34665
"\276\376\377\377" # Uses: 37445
"\000\000\000\000\000\000\000\005" # Uses: 34968
"\001\000\000\000" # Uses: 37552
"\001\000" # Uses: 38117
"\001\000\000\000\000\000\000\030" # Uses: 34765
"\376\377\377\377\377\377\377\377" # Uses: 34413
"\000\025" # Uses: 37782
"\007\000\000\000\000\000\000\000" # Uses: 34686
"$\000\000\000\000\000\000\000" # Uses: 34660
"\000\000\000\000" # Uses: 37380
"\000\000\000\016" # Uses: 37324
"\023\000" # Uses: 37746
"\014\000\000\000\000\000\000\000" # Uses: 34432
"\003\000\000\000\000\000\000\000" # Uses: 34539
"\377\003" # Uses: 37713
"\035\000" # Uses: 37468
"\001\023" # Uses: 37532
"\377\377" # Uses: 37664
"\002\000\000\000\000\000\000\000" # Uses: 34642
"\377u" # Uses: 37406
"\000[" # Uses: 37578
"\001\000\000\000\000\000\000\001" # Uses: 33967
"\000\000\000\231" # Uses: 37099
"\000\000\000\000\000\000\000\033" # Uses: 34136
"\025\000" # Uses: 37218
"\002\001\000\000" # Uses: 36922
"w\001" # Uses: 36825
"\001\000\000\032" # Uses: 36634
"\000\000" # Uses: 37089
"-\000\000\000\000\000\000\000" # Uses: 33858
"\000\000\0001" # Uses: 36675
"\377\377\377\377\377\377\001_" # Uses: 33572
"7\000\000\000" # Uses: 36408
"\003\000" # Uses: 36812
"?\000\000\000\000\000\000\000" # Uses: 33604
"0\000" # Uses: 36712
"\377\377\377\377\377\377\377\021" # Uses: 33394
"\377\377\377\377\377\377\377\017" # Uses: 33194
"\022\000\000\000" # Uses: 36037
"\377\377\377\377\377\377\377p" # Uses: 32427
"\001\024" # Uses: 35547
"\377\004" # Uses: 35306
"\270B\000\000\000\000\000\000" # Uses: 32006
"\000\000\000:" # Uses: 33896
"\024\000" # Uses: 32049
"\0006" # Uses: 30883
"\377\377\377\010" # Uses: 29506
"\000I" # Uses: 28705
"\001\000\000\000\000\000\000\000" # Uses: 24909
"\001\001" # Uses: 25102
"\001\000\000\021" # Uses: 13699
"\016\000" # Uses: 13865
"\355\000\000\000\000\000\000\000" # Uses: 5868
###### End of recommended dictionary. ######
Done 21546644 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.5A5aTMd3By corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.ShNsG7xsrn corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 121
```
"3\337K\371" # Uses: 498
"\034\000\000\000" # Uses: 438
"\377\377\377\001" # Uses: 495
"\377\377\377\377\377\377\377\004" # Uses: 454
"\001\000" # Uses: 462
"a-ruthenti" # Uses: 500
"\254\013U[" # Uses: 436
"co" # Uses: 423
"prox" # Uses: 459
"prvxy-authenticate" # Uses: 436
"oe" # Uses: 426
"\020\000\000\000" # Uses: 449
"trans" # Uses: 433
"toa" # Uses: 388
"tie" # Uses: 390
"content-au" # Uses: 364
"\377\377\377\377\377\377\377\002" # Uses: 400
"\001\000\000\000\000\000\000z" # Uses: 382
"\324Qb\322" # Uses: 396
"\377\377\377\377\377\377\377<" # Uses: 411
"transicbte" # Uses: 342
"ng" # Uses: 387
"\022\000\000\000\000\000\000\000" # Uses: 354
"contnte-langth" # Uses: 387
"ki" # Uses: 337
"proxy-authenticatn" # Uses: 345
"transfer-enboding" # Uses: 358
"!a" # Uses: 362
"thenti" # Uses: 357
"toaut%henticate" # Uses: 302
"toding" # Uses: 344
"en" # Uses: 283
"\377\034" # Uses: 342
"transfer-encoding" # Uses: 312
"\322bQ\324" # Uses: 265
"\000\000\377\246" # Uses: 278
"\376\377\377V" # Uses: 289
"in" # Uses: 271
"\377\377\377\377\377\377\377K" # Uses: 282
"\001\000\000\000\000\000\000\035" # Uses: 268
"\002\000\000\000" # Uses: 275
"\377\377\377\007" # Uses: 269
"ig" # Uses: 271
"set-oockie" # Uses: 255
"inet" # Uses: 223
"\000\227" # Uses: 253
"i~g" # Uses: 230
"\013\000\000\000\000\000\000\000" # Uses: 211
"ini" # Uses: 234
"\001\000\000\002" # Uses: 230
"kg" # Uses: 226
"ret-cokyie`" # Uses: 197
"ingie" # Uses: 207
"\001\003" # Uses: 200
"\010\000\000\000" # Uses: 198
"ing`" # Uses: 197
"eing" # Uses: 165
"\377\377\377\005" # Uses: 163
"kie2" # Uses: 165
"lctent-l" # Uses: 173
"\024\000\000\000" # Uses: 137
"inl" # Uses: 138
"\004UUUUUUU" # Uses: 134
"content-y-abaslcu" # Uses: 146
"kt\357O" # Uses: 114
"\377\005" # Uses: 109
"\005\000\000\000\000\000\000\000" # Uses: 109
"inie" # Uses: 106
"proxy-aut-`enticate" # Uses: 85
"basic" # Uses: 92
"\322\004\000\000\000\000\000\000" # Uses: 82
"\227\000\000\000\000\000\000\000" # Uses: 73
"W\377\377\377" # Uses: 58
"\377\377\377\006" # Uses: 46
"ani" # Uses: 48
"\001\227" # Uses: 28
"\216\377\377\377" # Uses: 23
"0p" # Uses: 5
###### End of recommended dictionary. ######
Done 1576211 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.ShNsG7xsrn corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.iMVtx1QQQs corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"\253\252\252\252\252\252\252\002" # Uses: 1559
"\001\000\000\000\000\000\000\000" # Uses: 1587
"+\002" # Uses: 1559
"-\001" # Uses: 1602
": 5" # Uses: 1653
"\377\377\377\377\377\377\377\030" # Uses: 1564
"htr" # Uses: 1492
"\000\000\000\000\000\000\000\177" # Uses: 1591
"-0 0" # Uses: 1504
"0 4 uP/:.1 2 OK" # Uses: 1437
"P.1/20 : P.1/20" # Uses: 1351
"en0" # Uses: 1407
"1Cont" # Uses: 1479
"xHation:C" # Uses: 1308
"\001\000\000\000\000\000\000\015" # Uses: 1400
"6aJN" # Uses: 1364
"\001\2136{" # Uses: 1300
"///\377\377n\326" # Uses: 1307
"+2\376\377T" # Uses: 1286
"\376\377\377\377http:Co\210tent-Leng" # Uses: 1215
"0nd  301 Lo" # Uses: 1127
"\"\001\000\000\000\000\000\000" # Uses: 1194
"ciff" # Uses: 1256
"htba\374" # Uses: 1137
"http://1" # Uses: 1163
"0\331d" # Uses: 1205
"xHirth: 2" # Uses: 1168
"oTTe\223o\254ing" # Uses: 1134
"MJa6" # Uses: 1096
"\3461" # Uses: 1137
"\227\227\227\2274" # Uses: 1028
"-7864" # Uses: 1090
"r\344\346=\344\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346\346y: 0" # Uses: 940
"xHion:xHT" # Uses: 998
"\377\377\377\377\377\377\377\007" # Uses: 1021
"Lao ct\307\0201d\020\020\020i" # Uses: 995
"on:" # Uses: 991
"'\376\377\377\377http:Content-Leng" # Uses: 944
"\001\000\000\000\000\000\013\032" # Uses: 939
"\001\000\000\000\000\000\002\223" # Uses: 904
"r\344\346=\344\346\346\346\346\346\346\346\346\346\346\346P/1.1 301 Moved" # Uses: 825
"]\353\015\000" # Uses: 889
"Lao ct\020\343\020\020i" # Uses: 931
"\376\377\377\377h\377\377pt:t ct\020\020\020\020i" # Uses: 834
"-Enco" # Uses: 828
"\003\000\000\000" # Uses: 923
"1 301 Moved" # Uses: 810
"4\001" # Uses: 804
"\377\377\001+" # Uses: 776
"\003\377\377\377\377\377\377\377" # Uses: 719
"\210\267\226\223n:xHT" # Uses: 715
"th: 5" # Uses: 701
"-a" # Uses: 593
"p://1" # Uses: 600
"5\001:" # Uses: 553
":0" # Uses: 522
"\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\004\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014OK" # Uses: 442
"\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014#\014\014\004\014\014\014\014\014\014\014on:\014\014\014\0140\014\014\014\014" # Uses: 427
"\000\000\000\310" # Uses: 478
"\376\377\377\377http:Content-Leng" # Uses: 431
"1.1 3M0 1oved" # Uses: 476
"\001\000\000\252" # Uses: 414
"\376\377\377\377http:Cont-7864<ng" # Uses: 395
"\014\014\014nv" # Uses: 399
"\377\377\377\377\377\377\377\350" # Uses: 314
"b-93" # Uses: 304
"\377\377\377\377\377\377\377\024" # Uses: 291
"e: a" # Uses: 294
"\032Locatimn: hxxH\324TP405  K Not   foun,aliel,on: keep,aliel,o\254ing,a" # Uses: 199
"N\000\000\000\000\000\000\000" # Uses: 223
"rHio" # Uses: 222
"P/20" # Uses: 226
"nv" # Uses: 213
"htt" # Uses: 137
"0 *n" # Uses: 128
"26" # Uses: 97
"\001\000\000\000\000\000\000\016" # Uses: 12
"\377\377\377\377\377\377\377+" # Uses: 19
###### End of recommended dictionary. ######
Done 4011582 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.iMVtx1QQQs corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.2YENkIHOVb corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\004\377\377\377\377\377\377\377" # Uses: 1954
"\017\373\377\036" # Uses: 2019
"\377\377\377\010" # Uses: 1944
"2: 2" # Uses: 1814
"\006UUUUUUU" # Uses: 1878
"\001\000\000\000\000\000\001\000" # Uses: 1803
"\254o\216\320" # Uses: 1776
"K4\3364" # Uses: 1780
"\000\000\000\000\000\000\000\004" # Uses: 1709
"\377\377\377\021" # Uses: 1665
";\012\217n" # Uses: 1653
"\005UUUUUUU" # Uses: 1647
"\377\377\377\260" # Uses: 1620
"4\3364K" # Uses: 1574
"\315\\v\370" # Uses: 1570
"\021\001\000\000\000\000\000\000" # Uses: 1582
"\013\252\252\252\252\252\252\252" # Uses: 1449
"\011\2752," # Uses: 1521
"\000\000\000\001" # Uses: 1405
"\217\376\377\377" # Uses: 1404
"\377\377\377\377\377\377\377\274" # Uses: 1361
"\000\000\000\000\000\000\000\200" # Uses: 1295
"\377\377\377\377\377\377\377\003" # Uses: 1330
"\221\205\233\027" # Uses: 1357
"VUUUUUU\005" # Uses: 1282
"\000\020\000\000\000\000\000\000" # Uses: 1226
"ans" # Uses: 1283
"\001\001" # Uses: 1048
"v\202K\252" # Uses: 1017
"1\035" # Uses: 1060
"\000\000\000\000\000\000\000&" # Uses: 994
"\000\000\000\000\000\000\000\020" # Uses: 1010
"\377\377\377\377\377\377\377\010" # Uses: 1002
"\011\342\365\247" # Uses: 905
"\377\377\377\005" # Uses: 944
"*\225\012t" # Uses: 938
"\377\377\377\377\377\377\377\007" # Uses: 878
"\000\000\000\011" # Uses: 960
"\000\000\000\000\000\003\301\020" # Uses: 846
"\377\377\377" # Uses: 825
"1\017" # Uses: 777
"1]" # Uses: 825
"\001\226\020\261" # Uses: 758
"L4\3364" # Uses: 689
"\014\000\000\000\000\000\000\000" # Uses: 699
"\377\377\377\377\377\377\000I" # Uses: 700
"\240\252\030\261" # Uses: 704
"\024\000\000\000" # Uses: 617
"\003\000\000\000\000\000\000\000" # Uses: 624
"\233\377\377\377" # Uses: 628
"\001\000\000\011" # Uses: 587
"\000\000\000\000\000\000\000\221" # Uses: 578
"3\337K\371" # Uses: 562
"V\321\236N" # Uses: 558
"\377\377\377\002" # Uses: 500
"!\000\000\000\000\000\000\000" # Uses: 486
"+\3672," # Uses: 442
"\232\376\377\377" # Uses: 416
"\317\263\213\027" # Uses: 408
"#\000\000\000\000\000\000\000" # Uses: 401
"\324\306\265\224" # Uses: 384
"\014\014\014\014\010\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014-744444&3.1" # Uses: 346
"-3" # Uses: 350
"\000\000\000\000\000\000\000\010" # Uses: 346
"\307\231\242\321" # Uses: 336
"\257\303\230\247" # Uses: 306
"\010\000\000\000" # Uses: 290
"\352ro\366" # Uses: 316
"\377\377\377\377\377\377\377O" # Uses: 218
"~\377\377\377\377\377\377\377" # Uses: 182
"/Z\024^" # Uses: 163
"\001\000\000\000\000\000\000 " # Uses: 145
"b\012\000\000\000\000\000\000" # Uses: 129
"\021\000\000\000\000\000\000\000" # Uses: 133
"\016\000" # Uses: 89
"\252K\202v" # Uses: 90
"\000\000\000\000\000\000\000\326" # Uses: 57
"8P/1.1 2QQQQ0" # Uses: 20
###### End of recommended dictionary. ######
Done 2378871 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.2YENkIHOVb corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.8kEG7krUXg corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 121
```
"\005\000\000\000\000\000\000\000" # Uses: 77527
"D\000\000\000\000\000\000\000" # Uses: 77146
"\377\377" # Uses: 78249
"\000\000" # Uses: 77683
"\377\377\377\377\377\377\377\377" # Uses: 77230
"\000\000\000\000\000\000\000\002" # Uses: 77177
"\024\000\000\000\000\000\000\000" # Uses: 77189
"\023\000\000\000\000\000\000\000" # Uses: 77450
"\000\000\000\000\000\001^\233" # Uses: 77869
"\376\377\377\377\377\377\377\376" # Uses: 76887
"\001\000\000\000\000\000\000\006" # Uses: 76978
"P\000\000\000\000\000\000\000" # Uses: 77516
"\010\000\000\000\000\000\000\000" # Uses: 76812
" \000\000\000\000\000\000\000" # Uses: 77654
"\003\000\000\000\000\000\000\000" # Uses: 77771
"\001\000\000\000\000\000\000\020" # Uses: 77396
"\001\000\000\000\000\000\000\007" # Uses: 77034
"\377\377\377\377\377\377\377\270" # Uses: 77154
"U\000\000\000\000\000\000\000" # Uses: 77250
"\001\000\000\000\000\000\000\000" # Uses: 77818
"\"\000\000\000\000\000\000\000" # Uses: 77409
"\001\000\000\000\000\000\000\001" # Uses: 76638
"\007\000\000\000\000\000\000\000" # Uses: 77038
"9\000\000\000\000\000\000\000" # Uses: 76984
"\011\000\000\000\000\000\000\000" # Uses: 76950
"\000\000\000\000\000\000\000\000" # Uses: 76482
"\376\377\377\377\377\377\377\377" # Uses: 76591
"\010\010\260H" # Uses: 77300
"\010\010\000\001" # Uses: 76185
"\032\000\000\000\000\000\000\000" # Uses: 75900
"\010\000" # Uses: 76639
"<\000" # Uses: 76969
"\000\000\000\013" # Uses: 76290
"\377\377\377\377\377\377\377\005" # Uses: 75436
"\010\007\373\013" # Uses: 76544
"\004\000\000\000\000\000\000\000" # Uses: 75299
"\010\010\010H" # Uses: 76033
"\000\000\000\022" # Uses: 76372
"\000\000\000\363" # Uses: 75869
"\010\010\010r" # Uses: 75209
"\376\377\377\377\377\377\377?" # Uses: 74726
"\003\000\000\000" # Uses: 75119
"\030\000\000\013" # Uses: 74811
"\012\010\010H" # Uses: 74661
"\010\010\010\013" # Uses: 74331
"\302\377\377\377" # Uses: 74555
"\0100\000\013" # Uses: 74486
"\000\000\000\000\000\000\000\377" # Uses: 73853
"\001\013" # Uses: 73033
"\010\376\010H" # Uses: 72358
"\010\010\000\013" # Uses: 72358
"\000\000\000\000\000\000\000\200" # Uses: 71173
"\000\000\000\377" # Uses: 71625
"\010\010A\013" # Uses: 71143
"\001\362" # Uses: 70855
"%\010\010H" # Uses: 70815
"\376\377\377\366" # Uses: 69716
"\010\012\000\276" # Uses: 69268
"\010\010\000\335" # Uses: 69123
"\357\000\000\000" # Uses: 69758
"\010)\010H" # Uses: 69548
"\362\377\377\377" # Uses: 68653
"\357\367\367\267" # Uses: 68583
"\010\011\000\013" # Uses: 68514
"\376\377\377w" # Uses: 68265
"\010\372\367H" # Uses: 66676
"a\377\377\377" # Uses: 66058
"\010\010\020\013" # Uses: 65349
"\001\000\000\000\000\000\000\010" # Uses: 63760
"\010\013\000\000" # Uses: 62801
"\010\010\010@" # Uses: 62557
"\010O\000\013" # Uses: 61053
"\000\000\000\314" # Uses: 42230
"\261\377\377\377" # Uses: 28626
"Ch\000\000\000\215um.org" # Uses: 17084
"\000\015" # Uses: 15070
"\002\000\000\000\000\000\000\000" # Uses: 14828
"\015\000\000\000\000\000\000\000" # Uses: 13289
###### End of recommended dictionary. ######
Done 66118098 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.8kEG7krUXg corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.i2npebpUoj corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000\254" # Uses: 1895
"\177\377\377\377\377\377\377\377" # Uses: 1920
"Ver$" # Uses: 1936
"\001\010" # Uses: 1893
"3\000\000\000\000\000\000\000" # Uses: 1836
"\377\377\377\377\377\377\377\005" # Uses: 1752
"Notontence" # Uses: 1706
"^NotAf" # Uses: 1799
"\360\377\377\377" # Uses: 1853
"nque" # Uses: 1795
"7\000\000\000" # Uses: 1845
"nq~ueny" # Uses: 1689
"Versiosio[" # Uses: 1676
"\000\024" # Uses: 1849
"\\\017=\000" # Uses: 1649
"b!\000\000" # Uses: 1726
"BlockedSPSetTNotAfteru" # Uses: 1435
"etenqtTy" # Uses: 1561
"Sequdnc" # Uses: 1585
"\312\314\314\014" # Uses: 1639
"\213e\037 x*\000\000" # Uses: 1470
"\377\377\377\377\377\377\377\000" # Uses: 1549
"encotoe" # Uses: 1577
"ence" # Uses: 1649
"Notonc" # Uses: 1572
"Blocked.SPBl" # Uses: 1413
"BlockedSPSeTdSype" # Uses: 1403
"epn" # Uses: 1618
"\000\000\000\004" # Uses: 1605
"Cont" # Uses: 1569
"N[[[[[[[[[" # Uses: 1423
"\321\377\377\377" # Uses: 1615
"Versio" # Uses: 1535
"\376\377\377\375" # Uses: 1497
"nquence" # Uses: 1354
"\017\000\000\000\000\000\000\000" # Uses: 1358
"Snn" # Uses: 1348
"Noto" # Uses: 1395
"6\000" # Uses: 1438
"\315\314\314\014" # Uses: 1358
"equenn" # Uses: 1368
"BlocedSPS" # Uses: 1223
"Blo" # Uses: 1370
"\000\000\000\005" # Uses: 1375
"Sequenc" # Uses: 1317
"Noton~tpn" # Uses: 1260
"en[coto" # Uses: 1188
"Blocked.S" # Uses: 1111
"\374\377\377\377" # Uses: 1131
"\001\000*x *\000H" # Uses: 1079
"\013\000\000\000\000\000\000\000" # Uses: 1041
"enc" # Uses: 1025
"N[[[[[[[[[[[[[[[" # Uses: 867
"Sequepn" # Uses: 907
"SetTy(e" # Uses: 947
"NotBloAf" # Uses: 896
"\000\000\000\372" # Uses: 927
"\001\000\000\000\000\000\000\271" # Uses: 911
"Blocuence" # Uses: 818
"Co]ntern" # Uses: 859
"nl" # Uses: 813
"Se(e" # Uses: 805
"Blocko" # Uses: 801
"appName" # Uses: 730
"SSequen" # Uses: 658
"\376\377\377\330" # Uses: 674
"\001\000\000\000\000\000\000\007" # Uses: 588
"\000\000\000\000\000\000\000\032" # Uses: 341
"nquencec" # Uses: 331
"\377\004" # Uses: 287
"Contenenc" # Uses: 261
"N[[[[[[[[[[[[[[fter" # Uses: 204
"Not@ft" # Uses: 224
"\377\377\377\377\377\377\377\011" # Uses: 170
"BlockedSPkedSPBl\357" # Uses: 133
"No4ontence" # Uses: 98
"\377\377\377\377\377\377\377\033" # Uses: 80
"SSequenn" # Uses: 47
###### End of recommended dictionary. ######
Done 5213421 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.i2npebpUoj corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.SH6LrmlmeV corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#3256092	NEW    cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 51684 rss: 43Mb L: 1248/1600 MS: 1 CMP- DE: "\331\000\000\000\000\000\000\000"-
#3397002	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 51469 rss: 43Mb L: 610/1600 MS: 5 ChangeASCIIInt-ChangeByte-ChangeBinInt-ChangeByte-EraseBytes-
#4194304	pulse  cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52428 rss: 43Mb
#4383374	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52183 rss: 43Mb L: 243/1600 MS: 2 CopyPart-EraseBytes-
#4383673	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52186 rss: 43Mb L: 214/1600 MS: 4 InsertByte-ShuffleBytes-ChangeASCIIInt-EraseBytes-
#4391371	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52278 rss: 43Mb L: 191/1600 MS: 3 InsertByte-ChangeBinInt-EraseBytes-
#4392228	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52288 rss: 43Mb L: 183/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377\377\377\377\026"-
#4396675	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52341 rss: 43Mb L: 167/1600 MS: 2 InsertByte-EraseBytes-
#4396813	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52343 rss: 43Mb L: 146/1600 MS: 3 InsertRepeatedBytes-InsertByte-EraseBytes-
#4398965	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 52368 rss: 43Mb L: 132/1600 MS: 2 ChangeBinInt-EraseBytes-
#4416579	REDUCE cov: 187 ft: 592 corp: 100/26Kb lim: 4096 exec/s: 51959 rss: 43Mb L: 128/1600 MS: 4 CrossOver-ChangeASCIIInt-ChangeBit-EraseBytes-
#4434569	REDUCE cov: 187 ft: 593 corp: 101/26Kb lim: 4096 exec/s: 52171 rss: 43Mb L: 333/1600 MS: 5 CMP-ShuffleBytes-CrossOver-CMP-CMP- DE: "\000\000\000\020"-"\000\000\000\000\000\000\000\000"-"\017\000\000\000"-
#4435825	REDUCE cov: 187 ft: 593 corp: 101/26Kb lim: 4096 exec/s: 52186 rss: 43Mb L: 232/1600 MS: 1 EraseBytes-
#4436594	REDUCE cov: 187 ft: 593 corp: 101/26Kb lim: 4096 exec/s: 52195 rss: 43Mb L: 163/1600 MS: 4 ChangeBit-ShuffleBytes-CrossOver-EraseBytes-
#4452061	REDUCE cov: 187 ft: 593 corp: 101/26Kb lim: 4096 exec/s: 52377 rss: 43Mb L: 107/1600 MS: 2 ShuffleBytes-EraseBytes-
#4452273	REDUCE cov: 187 ft: 593 corp: 101/26Kb lim: 4096 exec/s: 52379 rss: 43Mb L: 98/1600 MS: 2 ChangeBinInt-EraseBytes-
#4790458	REDUCE cov: 187 ft: 593 corp: 101/26Kb lim: 4096 exec/s: 52070 rss: 43Mb L: 1226/1600 MS: 5 EraseBytes-InsertByte-PersAutoDict-ChangeBinInt-CrossOver- DE: "\377\377\377\007"-
#4817377	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52362 rss: 43Mb L: 140/1600 MS: 4 CrossOver-EraseBytes-ShuffleBytes-CrossOver-
#4838228	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52023 rss: 43Mb L: 138/1600 MS: 1 EraseBytes-
#4843394	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52079 rss: 43Mb L: 135/1600 MS: 1 EraseBytes-
#4863360	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52294 rss: 43Mb L: 128/1600 MS: 1 EraseBytes-
#4970428	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52320 rss: 43Mb L: 238/1600 MS: 3 PersAutoDict-CrossOver-EraseBytes- DE: "\003\000\000\000\000\000\000\000"-
#4974102	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52358 rss: 43Mb L: 235/1600 MS: 4 InsertRepeatedBytes-InsertByte-ChangeByte-EraseBytes-
#4979977	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52420 rss: 43Mb L: 201/1600 MS: 5 ChangeASCIIInt-InsertRepeatedBytes-ChangeASCIIInt-ChangeBinInt-EraseBytes-
#4991423	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 51993 rss: 43Mb L: 193/1600 MS: 4 EraseBytes-CopyPart-CMP-PersAutoDict- DE: "\004\000\000\000\000\000\000\000"-"\001\000\000\000\000\000\000\245"-
#5027261	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52367 rss: 43Mb L: 104/1600 MS: 3 EraseBytes-ChangeBinInt-EraseBytes-
#5031202	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52408 rss: 43Mb L: 100/1600 MS: 1 EraseBytes-
#5083547	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52407 rss: 43Mb L: 99/1600 MS: 5 InsertByte-ChangeByte-InsertByte-InsertByte-EraseBytes-
#5097348	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52013 rss: 43Mb L: 96/1600 MS: 2 ChangeByte-EraseBytes-
#5118679	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52231 rss: 43Mb L: 1204/1600 MS: 1 EraseBytes-
#5151520	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52035 rss: 43Mb L: 121/1600 MS: 5 PersAutoDict-ChangeASCIIInt-CMP-ShuffleBytes-EraseBytes- DE: "\360\000\000\000\000\000\000\000"-"\001\000\000\000\000\000\001@"-
#5153156	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52052 rss: 43Mb L: 102/1600 MS: 1 EraseBytes-
#5188205	REDUCE cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52406 rss: 43Mb L: 96/1600 MS: 4 ChangeASCIIInt-PersAutoDict-EraseBytes-InsertByte- DE: "\001\001\000\000\000\000\000\000"-
#6309015	DONE   cov: 187 ft: 593 corp: 101/25Kb lim: 4096 exec/s: 52140 rss: 43Mb
###### Recommended dictionary. ######
"\011\000" # Uses: 15155
"\001\000" # Uses: 15030
"\000\010" # Uses: 14765
"\001\000\000\000\000\000\000\245" # Uses: 14941
"\377\377\377\002" # Uses: 15103
"\001\000\000\000\000\000\000\017" # Uses: 15010
"\377\033" # Uses: 15002
"\016\000\000\000\000\000\000\000" # Uses: 15015
"\377\377" # Uses: 14900
"\003\000\000\000\000\000\000\000" # Uses: 14973
"\377\377\377\007" # Uses: 15245
"\000\000\000\000\000\000\000\001" # Uses: 15040
"\000\000" # Uses: 15011
"\005UUUUUUV" # Uses: 15037
"\001\000\000\000\000\000\000\000" # Uses: 14828
"\377\377\377\377" # Uses: 14817
"\377\377\377\377\377\377\377\006" # Uses: 14983
".\002\000\000\000\000\000\000" # Uses: 14873
"\377\377\377\377\377\377\377\003" # Uses: 15026
"\001\000\002\000" # Uses: 14897
"\001\000)\265m:u!" # Uses: 14879
"\001\001\000\000\000\000\000\000" # Uses: 14989
"\011\000\000\000" # Uses: 14909
"\301\000\000\000\000\000\000\000" # Uses: 15016
"\377\377\377\377\377\377\377\026" # Uses: 14878
"\004UUUUUUU" # Uses: 14684
"\035\000" # Uses: 14790
"\001\000\000\000\000\000\000\005" # Uses: 14875
"\010\000\000\000\000\000\000\000" # Uses: 14833
"\004\000\000\000" # Uses: 14709
"\000\000\000\034" # Uses: 14738
"?\001\000\000\000\000\000\000" # Uses: 14620
"\360\000\000\000\000\000\000\000" # Uses: 14573
"\377\377\377\377\377\377\377\177" # Uses: 13347
"\377\007" # Uses: 13082
"\007\000\000\000\000\000\000\000" # Uses: 12779
"\005\000\000\000\000\000\000\000" # Uses: 11667
"\331\000\000\000\000\000\000\000" # Uses: 6794
"\000\000\000\020" # Uses: 4008
"\000\000\000\000\000\000\000\000" # Uses: 4012
"\017\000\000\000" # Uses: 4029
"\004\000\000\000\000\000\000\000" # Uses: 2804
"\001\000\000\000\000\000\001@" # Uses: 2446
###### End of recommended dictionary. ######
Done 6309015 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.SH6LrmlmeV corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.DyiZUhgvlE corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#6838207	REDUCE cov: 435 ft: 694 corp: 128/15144b lim: 4096 exec/s: 65125 rss: 43Mb L: 240/2254 MS: 1 EraseBytes-
#6857772	REDUCE cov: 435 ft: 694 corp: 128/15143b lim: 4096 exec/s: 65312 rss: 43Mb L: 33/2254 MS: 5 ChangeBinInt-CopyPart-EraseBytes-CopyPart-CopyPart-
#6859038	REDUCE cov: 435 ft: 694 corp: 128/15139b lim: 4096 exec/s: 65324 rss: 43Mb L: 175/2254 MS: 1 EraseBytes-
#6864807	REDUCE cov: 435 ft: 694 corp: 128/15126b lim: 4096 exec/s: 65379 rss: 43Mb L: 1254/2254 MS: 4 PersAutoDict-PersAutoDict-ChangeByte-EraseBytes- DE: "\001\264"-"\017\000\000 "-
#6873588	REDUCE cov: 435 ft: 694 corp: 128/15121b lim: 4096 exec/s: 65462 rss: 43Mb L: 235/2254 MS: 1 EraseBytes-
#6899905	REDUCE cov: 435 ft: 694 corp: 128/15089b lim: 4096 exec/s: 65093 rss: 43Mb L: 1222/2254 MS: 2 ChangeBinInt-EraseBytes-
#6908251	REDUCE cov: 435 ft: 694 corp: 128/15078b lim: 4096 exec/s: 65172 rss: 43Mb L: 249/2254 MS: 1 EraseBytes-
#7004657	REDUCE cov: 435 ft: 694 corp: 128/15073b lim: 4096 exec/s: 65464 rss: 43Mb L: 201/2254 MS: 1 EraseBytes-
#7022593	REDUCE cov: 435 ft: 694 corp: 128/15070b lim: 4096 exec/s: 65024 rss: 43Mb L: 217/2254 MS: 1 EraseBytes-
#7058905	REDUCE cov: 435 ft: 694 corp: 128/15064b lim: 4096 exec/s: 65360 rss: 43Mb L: 243/2254 MS: 2 CMP-EraseBytes- DE: "\377\202"-
#7062861	REDUCE cov: 435 ft: 694 corp: 128/15062b lim: 4096 exec/s: 65396 rss: 43Mb L: 215/2254 MS: 1 EraseBytes-
#7111698	REDUCE cov: 435 ft: 694 corp: 128/15033b lim: 4096 exec/s: 65244 rss: 43Mb L: 1631/2254 MS: 2 ChangeASCIIInt-CrossOver-
#7131456	REDUCE cov: 435 ft: 694 corp: 128/15027b lim: 4096 exec/s: 65426 rss: 43Mb L: 193/2254 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#7135273	REDUCE cov: 435 ft: 694 corp: 128/15000b lim: 4096 exec/s: 65461 rss: 43Mb L: 710/2254 MS: 2 EraseBytes-InsertRepeatedBytes-
#7141356	REDUCE cov: 435 ft: 694 corp: 128/14986b lim: 4096 exec/s: 65517 rss: 43Mb L: 1208/2254 MS: 3 CopyPart-InsertByte-EraseBytes-
#7226172	REDUCE cov: 435 ft: 694 corp: 128/14985b lim: 4096 exec/s: 65100 rss: 43Mb L: 151/2254 MS: 1 EraseBytes-
#7231867	REDUCE cov: 435 ft: 694 corp: 128/14984b lim: 4096 exec/s: 65151 rss: 43Mb L: 155/2254 MS: 5 CopyPart-ChangeBit-CrossOver-ChangeASCIIInt-EraseBytes-
#7256020	REDUCE cov: 435 ft: 694 corp: 128/14982b lim: 4096 exec/s: 65369 rss: 43Mb L: 57/2254 MS: 3 EraseBytes-ChangeBit-PersAutoDict- DE: "\200\000"-
#7303467	REDUCE cov: 435 ft: 694 corp: 128/14981b lim: 4096 exec/s: 65209 rss: 43Mb L: 29/2254 MS: 2 EraseBytes-CopyPart-
#7450523	REDUCE cov: 435 ft: 694 corp: 128/14980b lim: 4096 exec/s: 65355 rss: 43Mb L: 38/2254 MS: 1 EraseBytes-
#7484689	REDUCE cov: 435 ft: 694 corp: 128/14975b lim: 4096 exec/s: 65084 rss: 43Mb L: 210/2254 MS: 1 EraseBytes-
#7487724	REDUCE cov: 435 ft: 694 corp: 128/14974b lim: 4096 exec/s: 65110 rss: 43Mb L: 174/2254 MS: 5 PersAutoDict-CopyPart-ChangeBinInt-InsertByte-EraseBytes- DE: "b\000\000\000\000\000\000\000"-
#7512780	REDUCE cov: 435 ft: 694 corp: 128/14973b lim: 4096 exec/s: 65328 rss: 43Mb L: 173/2254 MS: 1 EraseBytes-
#7517321	REDUCE cov: 435 ft: 694 corp: 128/14972b lim: 4096 exec/s: 65368 rss: 43Mb L: 209/2254 MS: 1 EraseBytes-
#7529312	REDUCE cov: 435 ft: 694 corp: 128/14967b lim: 4096 exec/s: 64907 rss: 43Mb L: 230/2254 MS: 1 EraseBytes-
#7587783	REDUCE cov: 435 ft: 694 corp: 128/14966b lim: 4096 exec/s: 65411 rss: 43Mb L: 64/2254 MS: 1 EraseBytes-
#7615419	REDUCE cov: 435 ft: 694 corp: 128/14965b lim: 4096 exec/s: 65089 rss: 43Mb L: 78/2254 MS: 1 EraseBytes-
#7708239	REDUCE cov: 435 ft: 694 corp: 128/14964b lim: 4096 exec/s: 65324 rss: 43Mb L: 44/2254 MS: 5 CopyPart-EraseBytes-InsertRepeatedBytes-CopyPart-EraseBytes-
#7728408	REDUCE cov: 435 ft: 694 corp: 128/14963b lim: 4096 exec/s: 64944 rss: 43Mb L: 77/2254 MS: 4 CopyPart-ChangeBinInt-EraseBytes-CopyPart-
#7767906	REDUCE cov: 435 ft: 694 corp: 128/14950b lim: 4096 exec/s: 65276 rss: 43Mb L: 230/2254 MS: 3 ShuffleBytes-CopyPart-EraseBytes-
#7788142	REDUCE cov: 435 ft: 694 corp: 128/14949b lim: 4096 exec/s: 64901 rss: 43Mb L: 76/2254 MS: 1 EraseBytes-
#7802051	REDUCE cov: 435 ft: 694 corp: 128/14948b lim: 4096 exec/s: 65017 rss: 43Mb L: 1630/2254 MS: 4 ShuffleBytes-ChangeByte-ChangeBit-EraseBytes-
#7808149	REDUCE cov: 435 ft: 694 corp: 128/14946b lim: 4096 exec/s: 65067 rss: 43Mb L: 708/2254 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: "$\006\012+\006\001\004\001\202\332K/\001\014\0260.0.91."-
#7846439	DONE   cov: 435 ft: 694 corp: 128/14946b lim: 4096 exec/s: 64846 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\004" # Uses: 19190
"\001\020" # Uses: 21034
"\000\000\000\000\000\000\000\000" # Uses: 19086
"\200\000\000\000" # Uses: 20127
"\001\200" # Uses: 20573
"%\000\000\000\000\000\000\000" # Uses: 18895
"\000\000\000\001" # Uses: 20119
"\013\000" # Uses: 20753
"\000\000\000\000\000\000\000\026" # Uses: 18902
"\005\000\000\000" # Uses: 20027
"\377\377\377:" # Uses: 20131
"\332K/\001\014T1.2097024.29.0.0.1.16275.0.0.16256.2.34359738351.111.111.9" # Uses: 13366
"\000\000\000\000\000\000\000\322" # Uses: 19290
"\001\264" # Uses: 20571
"1.16381.268435330.268435406.78.78.78.78.78.78.78.78.78.78.78.78." # Uses: 13253
"8.49.46.49.54.51.56.49.46.50.54.56.52.51.53.51.51.48.46.50.54.56" # Uses: 13568
"\000\000\000\036" # Uses: 19696
"\001\000\000\000\000\000\000\"" # Uses: 18951
"`\001\000\000\000\000\000\000" # Uses: 18795
"\376\377\377\377\377\377\377\377" # Uses: 18278
"\377\377\377\377\377\377\010\230" # Uses: 17533
"\364\000\000\000\000\000\000\000" # Uses: 17569
"\377\377\377\377\377\377\377\377" # Uses: 17540
"\001\012" # Uses: 18736
"\000\000\000\000" # Uses: 17581
"\000\000\000\003" # Uses: 17091
"#\000\000\000\000\000\000\000" # Uses: 16304
"$\006\012+\006\001\004\001\202\332K/\001\014\0260.0.91." # Uses: 13819
"b\000\000\000\000\000\000\000" # Uses: 15951
"\000\000\000\232" # Uses: 15431
"\000\000\000\000\000\000\000*" # Uses: 14972
"\235\003\000\000\000\000\000\000" # Uses: 14586
"2\001\000\000\000\000\000\000" # Uses: 14167
"\200\000" # Uses: 13929
":\001\000\000\000\000\000\000" # Uses: 12010
"J0.0.31.14848.64.0.0.0.0.0.31.31.31.31.31.31.31.110.128.9.45.107" # Uses: 7975
"\001\000\000\000\000\000\021\260" # Uses: 10865
"\000\003" # Uses: 10978
"\012\000" # Uses: 9519
"\001\000\000\000\000\000\000\000" # Uses: 8854
"\001\001" # Uses: 3445
"\017\000\000 " # Uses: 2978
"\377\202" # Uses: 1683
###### End of recommended dictionary. ######
Done 7846439 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.DyiZUhgvlE corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.H9laf5Aqyg corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"jp" # Uses: 38208
"\377\377\377\377\377\377\377\023" # Uses: 38078
"\200\000\000\000" # Uses: 38325
"\200\000\000\001" # Uses: 37825
"\007\000\000\000\000\000\000\000" # Uses: 37966
"o2" # Uses: 37772
"V\000\000\000\000\000\000\000" # Uses: 37744
".ex1o" # Uses: 37155
"&\000\000\000\000\000\000\000" # Uses: 37247
"U\0000" # Uses: 37553
"\031\000\000@" # Uses: 37204
"\377\001" # Uses: 37564
"\017\000\000\000" # Uses: 36877
"\346\011\000\000\200\254" # Uses: 37283
"U\374," # Uses: 37345
"\002\000\000\000\000\000\000\000" # Uses: 36654
"\000\002" # Uses: 36815
"\210\004\006" # Uses: 37033
"\030\000\000@" # Uses: 37009
"\021\000\000 " # Uses: 35989
"zs" # Uses: 35633
"\377\377\377\020" # Uses: 35807
"\003\000\000\000\000\000\000\000" # Uses: 35788
"U\024\006" # Uses: 34857
"Oo" # Uses: 35014
"22" # Uses: 34510
"U\260\006" # Uses: 33980
"\027\000\000@" # Uses: 34082
" \000\000\020" # Uses: 33774
"U\004\273" # Uses: 33957
" \000\000\021" # Uses: 33265
"\034\000" # Uses: 33514
"\377\033" # Uses: 32347
"us" # Uses: 32175
"\304\260" # Uses: 32098
"@\000\000\027" # Uses: 31667
"\023\000\000\000\000\000\000\000" # Uses: 31055
"\001\200" # Uses: 30984
"?j" # Uses: 30767
"U\004\016" # Uses: 30827
"\377\377\377\377\377\377\3779" # Uses: 30069
"\010\000\000\000\000\000\000\000" # Uses: 29857
"\241\000\000\003" # Uses: 30009
"\001\000\000\000\000\000\000\010" # Uses: 29437
"9\000\000\000\000\000\000\000" # Uses: 28782
"U\004\007" # Uses: 28305
"\026\000\000@" # Uses: 27729
"\377\377\377" # Uses: 27397
"\377\177" # Uses: 27045
"\022\000" # Uses: 26803
"\241\000\000\005" # Uses: 26411
"\012p" # Uses: 25191
"\001\000\000\000" # Uses: 24976
"\024\000" # Uses: 23639
"a\000\000\017" # Uses: 23055
"\022\000\000\000" # Uses: 22864
"\233\001\000\000\000\000\000\000" # Uses: 22645
"R\000\000\000\000\000\000\000" # Uses: 22123
"\201\000\000\007" # Uses: 21814
"?\000\000\015" # Uses: 21045
"\201\000" # Uses: 21107
"@\000\000\016" # Uses: 20044
"U\016\006" # Uses: 19803
"\001\000\000\000\000\000\000\004" # Uses: 16486
"\000\000\000\000\000\000\000\011" # Uses: 14579
"U\252\006" # Uses: 13553
".z" # Uses: 11661
"_\004\006" # Uses: 11313
"\005\000" # Uses: 10882
"US" # Uses: 10458
"\240\000\000\003" # Uses: 10012
"U\024" # Uses: 5275
"\001\036" # Uses: 5099
"\023\002dn \004" # Uses: 5133
"\001\000\000\016" # Uses: 4785
"\000\000\000\000\000\000\000@" # Uses: 4605
"\377\377" # Uses: 4112
"\001\000\000\000\000\000\000%" # Uses: 715
###### End of recommended dictionary. ######
Done 49737833 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.H9laf5Aqyg corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.1KcRInBG21 corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#39092205	NEW    cov: 699 ft: 1790 corp: 596/77Kb lim: 4580 exec/s: 372306 rss: 42Mb L: 162/2106 MS: 1 ShuffleBytes-
#39290678	REDUCE cov: 699 ft: 1791 corp: 597/77Kb lim: 4580 exec/s: 374196 rss: 42Mb L: 277/2106 MS: 3 CrossOver-ChangeByte-CrossOver-
#39745869	NEW    cov: 700 ft: 1792 corp: 598/78Kb lim: 4580 exec/s: 374961 rss: 42Mb L: 162/2106 MS: 1 ChangeByte-
#40108461	REDUCE cov: 700 ft: 1792 corp: 598/78Kb lim: 4580 exec/s: 374845 rss: 42Mb L: 80/2106 MS: 2 EraseBytes-ChangeBinInt-
#40194347	NEW    cov: 702 ft: 1794 corp: 599/78Kb lim: 4580 exec/s: 372169 rss: 42Mb L: 40/2106 MS: 1 ChangeByte-
#40288402	REDUCE cov: 702 ft: 1794 corp: 599/78Kb lim: 4580 exec/s: 373040 rss: 42Mb L: 172/2106 MS: 5 ChangeASCIIInt-EraseBytes-ShuffleBytes-ChangeByte-CMP- DE: "\225\000\000\000\000\000\000\000"-
#40302626	REDUCE cov: 702 ft: 1794 corp: 599/78Kb lim: 4580 exec/s: 373172 rss: 42Mb L: 164/2106 MS: 4 InsertByte-ChangeBinInt-EraseBytes-CMP- DE: "\215\000\000\000\000\000\000\000"-
#40921792	REDUCE cov: 704 ft: 1796 corp: 600/78Kb lim: 4580 exec/s: 372016 rss: 42Mb L: 69/2106 MS: 1 ChangeBit-
#41322088	NEW    cov: 705 ft: 1797 corp: 601/78Kb lim: 4580 exec/s: 372271 rss: 42Mb L: 69/2106 MS: 1 ChangeByte-
#41622041	REDUCE cov: 705 ft: 1797 corp: 601/78Kb lim: 4580 exec/s: 371625 rss: 42Mb L: 243/2106 MS: 3 EraseBytes-ShuffleBytes-CMP- DE: "\334\000\000\000\000\000\000\000"-
#41990403	REDUCE cov: 705 ft: 1797 corp: 601/78Kb lim: 4580 exec/s: 371596 rss: 42Mb L: 244/2106 MS: 2 EraseBytes-CMP- DE: "\335\000\000\000\000\000\000\000"-
#42098639	REDUCE cov: 705 ft: 1797 corp: 601/78Kb lim: 4580 exec/s: 372554 rss: 42Mb L: 1922/2106 MS: 1 EraseBytes-
#42628855	NEW    cov: 706 ft: 1798 corp: 602/78Kb lim: 4580 exec/s: 373937 rss: 42Mb L: 40/2106 MS: 1 ChangeBinInt-
#42808371	NEW    cov: 707 ft: 1799 corp: 603/78Kb lim: 4580 exec/s: 372246 rss: 42Mb L: 40/2106 MS: 1 ChangeBit-
#43149539	REDUCE cov: 707 ft: 1799 corp: 603/78Kb lim: 4580 exec/s: 371978 rss: 42Mb L: 162/2106 MS: 3 EraseBytes-PersAutoDict-InsertByte- DE: "\213\000\000\000\000\000\000\000"-
#43267972	REDUCE cov: 707 ft: 1799 corp: 603/77Kb lim: 4580 exec/s: 372999 rss: 42Mb L: 172/2106 MS: 3 EraseBytes-PersAutoDict-EraseBytes- DE: "\225\000\000\000\000\000\000\000"-
#43334683	NEW    cov: 707 ft: 1800 corp: 604/78Kb lim: 4580 exec/s: 373574 rss: 42Mb L: 69/2106 MS: 1 CopyPart-
#43612889	NEW    cov: 707 ft: 1801 corp: 605/78Kb lim: 4580 exec/s: 372759 rss: 42Mb L: 162/2106 MS: 1 ChangeByte-
#43841817	REDUCE cov: 707 ft: 1801 corp: 605/78Kb lim: 4580 exec/s: 371540 rss: 42Mb L: 225/2106 MS: 3 EraseBytes-CopyPart-CMP- DE: "\312\000\000\000\000\000\000\000"-
#43868935	NEW    cov: 707 ft: 1803 corp: 606/78Kb lim: 4580 exec/s: 371770 rss: 42Mb L: 69/2106 MS: 3 ShuffleBytes-ChangeASCIIInt-CopyPart-
#43929995	REDUCE cov: 707 ft: 1803 corp: 606/78Kb lim: 4580 exec/s: 372288 rss: 42Mb L: 219/2106 MS: 5 ChangeBit-EraseBytes-InsertByte-ChangeASCIIInt-InsertByte-
#44280596	NEW    cov: 707 ft: 1806 corp: 607/78Kb lim: 4580 exec/s: 372105 rss: 42Mb L: 162/2106 MS: 1 CopyPart-
#44420079	NEW    cov: 707 ft: 1807 corp: 608/78Kb lim: 4580 exec/s: 373277 rss: 42Mb L: 162/2106 MS: 3 ChangeBit-ChangeASCIIInt-CopyPart-
#44421525	NEW    cov: 707 ft: 1808 corp: 609/78Kb lim: 4580 exec/s: 373290 rss: 42Mb L: 162/2106 MS: 1 PersAutoDict- DE: "\353\001\000\000\000\000\000\000"-
#44867030	DONE   cov: 707 ft: 1808 corp: 609/78Kb lim: 4580 exec/s: 370801 rss: 42Mb
###### Recommended dictionary. ######
"QNCA" # Uses: 106300
"\010\000\000\000\000\000\000\000" # Uses: 105723
"\364ACN" # Uses: 105810
"\001\000\000\000\000\000\000\000" # Uses: 105080
"PNCA" # Uses: 105648
"ONCA" # Uses: 105496
"\000\000\000\000\000\000\000\004" # Uses: 104607
"\001\000\000\000\000\000\000\004" # Uses: 105010
"$\010AC" # Uses: 104664
"\011\001\000\000" # Uses: 104192
"f\000\000\000\000\000\000\000" # Uses: 104256
"\003\000\000\000\000\000\000\000" # Uses: 104062
"\004\000\000\000\000\000\000\000" # Uses: 104168
"$\000\000\000\000\000\000\000" # Uses: 104780
"%\010AC" # Uses: 103851
"\002\000\000\000\000\000\000\000" # Uses: 103519
"\011\002\000\000\000\000\000\000" # Uses: 103362
"\000\000\000\000\000\000\000:" # Uses: 102677
"\011\000\000\000\000\000\000\000" # Uses: 103041
"\000\000\000\000\000\000\000\025" # Uses: 101339
"3:,\004" # Uses: 101957
"MCA\226" # Uses: 100947
"\000\000\000\000\000\000\0002" # Uses: 100146
"\377\377\377\377\377\377\377\377" # Uses: 99863
"1\000\000\000\000\000\000\000" # Uses: 99292
"-\000\000\000\000\000\000\000" # Uses: 98282
"\000\000\000\000\000\000\000\000" # Uses: 98988
"5:,\004" # Uses: 98363
"\002\000" # Uses: 95726
"deee" # Uses: 94617
"\013\012\012\013" # Uses: 92317
"6:,\004" # Uses: 91172
"\376\377\377\377\377\377\377\377" # Uses: 90510
"\011ACN" # Uses: 80309
"\227\000\000\000\000\000\000\000" # Uses: 78049
"\001\000\000\000\000\000\000\010" # Uses: 69647
"\005\001\000\000\000\000\000\000" # Uses: 61777
"\001\000\000\000\000\000\000@" # Uses: 61068
".\000\000\000\000\000\000\000" # Uses: 51382
"\213\000\000\000\000\000\000\000" # Uses: 36881
"\353\001\000\000\000\000\000\000" # Uses: 35519
"\376\000\000\000\000\000\000\000" # Uses: 28563
"?i\276\275" # Uses: 17400
"0CNP" # Uses: 15007
"PNC\224" # Uses: 14865
"\211\000\000\000\000\000\000\000" # Uses: 13206
"\377\377\377\377\377\377\377P" # Uses: 12691
"\225\000\000\000\000\000\000\000" # Uses: 8075
"\215\000\000\000\000\000\000\000" # Uses: 8089
"\334\000\000\000\000\000\000\000" # Uses: 5697
"\335\000\000\000\000\000\000\000" # Uses: 4904
"\312\000\000\000\000\000\000\000" # Uses: 1776
###### End of recommended dictionary. ######
Done 44867030 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.1KcRInBG21 corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.4EhBz4S7nJ corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 122
```
"\007\000\000\000\000\000\000\000" # Uses: 3780
"\000\001\000\000\000\000\000\000" # Uses: 3715
"\377\377\377\377\377\377\377e" # Uses: 3765
"\000\000\000\000\000\000\000 " # Uses: 3814
"\000\000\000\000\000\000\000<" # Uses: 3738
"\001\000\000\000\000\000\000v" # Uses: 3663
"\002\377\377\377\377\377\377\377" # Uses: 3714
"\034\000\000\000\000\000\000\000" # Uses: 3788
"\006\377\377\377\377\377\377\377" # Uses: 3668
"\377\002" # Uses: 3628
"\001\000\000\000\000\000\000\004" # Uses: 3613
"\000\000\000\000\000\000\000\003" # Uses: 3510
"\377\377\377\377\377\377\377\035" # Uses: 3558
"\025\000\000\000\000\000\000\000" # Uses: 3524
"\020\000\000\000\000\000\000\000" # Uses: 3637
"\001\000\000\000\000\000\000*" # Uses: 3455
"\000\000\000\000\000\000\000\032" # Uses: 3511
"\024\000\000\000\000\000\000\000" # Uses: 3520
":\000\000\000\000\000\000\000" # Uses: 3509
"\377\377\377\377\377\377\377\027" # Uses: 3441
"\022\000\000\000\000\000\000\000" # Uses: 3320
"Q \011\000\000\000\000\000" # Uses: 3389
"\000\000\000\000\000\000\0006" # Uses: 3327
"\000\000\000\000\000\000\000\014" # Uses: 3412
"\001\000\000\000\000\000\000\010" # Uses: 3382
"\000\000\000\000\000\000\000\021" # Uses: 3276
"?\000\000\000\000\000\000\000" # Uses: 3355
"\001\000\000\000\000\000\000@" # Uses: 3312
"\001\000\000\000\000\000\000\030" # Uses: 3326
"\000\000\000\000\000\000\002\000" # Uses: 3220
".\000\000\000\000\000\000\000" # Uses: 3103
"\006\000\000\000\000\000\000\000" # Uses: 3224
"\377\377\377\377\377\377\377\031" # Uses: 3150
"A\000\000\000\000\000\000\000" # Uses: 3097
"\000\000\000\000\000\000\0009" # Uses: 3093
"\001\000\000\000\000\000\000S" # Uses: 2951
"\200\377\377\377\377\377\377\370" # Uses: 3064
"\000\000\000\000\000\000\000\016" # Uses: 2934
"\004\377\377\377\377\377\377\377" # Uses: 2836
"\000\000\000\000\000\000\000a" # Uses: 2807
"\035\000\000\000\000\000\000\000" # Uses: 2823
"%\000\000\000\000\000\000\000" # Uses: 2709
"\001\000\000\000\000\000\000\"" # Uses: 2664
"(\000\000\000\000\000\000\000" # Uses: 2739
"\001\000\000\000\000\000\000\023" # Uses: 2647
"\001\000\000\000\000\000\000\007" # Uses: 2495
"\003\377\377\377\377\377\377\377" # Uses: 2238
"\000\000\000\000\000\000\000\023" # Uses: 2372
"\000\000\000\000\000\000\000\031" # Uses: 2355
"\000\000\000\000\000\000\000\001" # Uses: 2313
"\023\000\000\000\000\000\000\000" # Uses: 2235
"\001\000\000\000\000\000\000\022" # Uses: 2205
"\001\000\000\000\000\000\000\016" # Uses: 2080
"\320\227\007\000\000\000\000\000" # Uses: 2135
"\377\377\377\377\377\377\377?" # Uses: 2104
"\000\000\000\000\000\000\000\002" # Uses: 2126
"\377\377\377\377\377\377\3775" # Uses: 2160
"\371\377\377\377\377\377\377\177" # Uses: 2131
"\000\000\000\003" # Uses: 2195
"\000\003" # Uses: 2151
"\357\000\000\000\000\000\000\000" # Uses: 1875
"\370\377\377\377\377\377\377\177" # Uses: 1908
"\376\000\000\000\000\000\000\000" # Uses: 1749
"\004\000" # Uses: 1700
"V\000\000\000\000\000\000\000" # Uses: 1619
"\377\377\377\377\377\377\377U" # Uses: 1561
"\377\377\377\377\377\377\377@" # Uses: 1521
"b\000\000\000\000\000\000\000" # Uses: 1270
"&\000\000\000\000\000\000\000" # Uses: 1139
"\000\000\000\000\000\000\000\010" # Uses: 816
"b\001\000\000\000\000\000\000" # Uses: 726
"6\003\000\000\000\000\000\000" # Uses: 626
"\000\000\000\000\000\000\000\005" # Uses: 652
"\037\000\000\000\000\000\000\000" # Uses: 586
"\377\377\377\377\377\377\377-" # Uses: 425
">\000\000\000\000\000\000\000" # Uses: 104
"\001\000\000\000\000\000\000\014" # Uses: 85
"\001\002\000\000\000\000\000\000" # Uses: 17
###### End of recommended dictionary. ######
Done 9745575 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.4EhBz4S7nJ corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.eHOsdKT0j7 corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\023\000\000\000\000\000\000\000" # Uses: 4184
"\000\000\007" # Uses: 4186
"\204h:\323\247\304\203\366\376\253\223\266\3773\";g\367-y" # Uses: 4127
"\001\000\000\000\000\000\004\037" # Uses: 4183
"test mntermediate ca" # Uses: 4102
"\377\377\377\377\377\377\377\233" # Uses: 3865
"\001\000\000\000\000\000\001\024" # Uses: 3942
"\001\000\000\000\000\000\001g" # Uses: 4052
"\024\000\000\000\000\000\000\000" # Uses: 3878
"U\035$" # Uses: 4021
"\\\001\000\000\000\000\000\000" # Uses: 3890
"\003\000\000\000" # Uses: 3992
"0!0\011\006\005+\016\003\002\032\005\000\004\024+\235\367\001Q\346\314\177!\241\0201y1(\341Z\232\223)" # Uses: 3762
"D\233\034[1\306\351\231\211fR>I\303\367s\300$\031\012" # Uses: 3762
"\032\000\000@" # Uses: 3801
"\001\000\000\000\000\000\000\015" # Uses: 3853
"\242\007\000\000\000\000\000\000" # Uses: 3652
"\202\015\000\000\000\000\000\000" # Uses: 3570
"U\035\021" # Uses: 3347
"\004\000" # Uses: 3283
"!\000\000\000\000\000\000\000" # Uses: 3172
"\000UUUUUUU" # Uses: 3198
"\000\"" # Uses: 3165
"test interoediate ca" # Uses: 3219
"\377\377\006$" # Uses: 3165
"\377\377\377\365" # Uses: 3109
"0!0\011\006\005+\016\003\002\032\005\000\004\024z\376\355\212\333\224\037\213\\-\333\031\320I\\\257A\255|d" # Uses: 3042
"\"\000\000\000\000\000\000\000" # Uses: 3052
"\377\377\377\373" # Uses: 3036
"\001\000\000\000\000\000\004\317" # Uses: 3011
"4\\\262\213\035\214\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 2921
"0!0\011\006\005+\016\003\002\032\005\000\004\024\230\325\362\346\342-\314\360\023\037!\221\341\237\201**g]\304" # Uses: 2688
"z\000\000\000\000\000\000\000" # Uses: 2691
"test inte\226\001\000\000\000\000\000\000 ca" # Uses: 2591
"0!0\011\006\005+\016\003\002\032\005\000\004\024\304\251s\000f$t\025\257\211\003\351\213Z\344w\255Y\217\211" # Uses: 2691
"\000\000\000\000\000\000\000\025" # Uses: 2607
"x\254\000\000\000\000\000\000" # Uses: 2571
"\201\000\000\033" # Uses: 2602
"\024\001\000\000\000\000\000\000" # Uses: 2347
"\000\000\002\252" # Uses: 2404
"\201\000\000\000" # Uses: 2326
"\012\000" # Uses: 2251
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \322%6\317\267\263.\271g\244\267\"\370o\320\247#\301$\211Q\222s\340J[0Z\316R{X" # Uses: 2284
"\035\000\000\000\000\000\000\000" # Uses: 2289
"\002\000" # Uses: 2170
"\377\377\000\010" # Uses: 2153
"\273\007\000\000\000\000\000\000" # Uses: 2052
"\000\000\000\000\000\000\016a" # Uses: 2051
"0!0\011\006\005+\016\003\002\032\005\000\004\024\320\227\027\366\320(\231T\272W\313?F@\261\365[\376\362\301" # Uses: 2039
"\376\377\377\377\377\377\377\377" # Uses: 1986
"4\\\262\213\035\204\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 1877
"|\000\000\000\000\000\000\000" # Uses: 2000
"\377\020" # Uses: 1914
"\035\000" # Uses: 1709
"\356\377\377\377" # Uses: 1724
"\377\377\377\377\377\377\377\017" # Uses: 1581
"D\233\034[1\306\351\231\011fR>I\301\367s\300$\031\012" # Uses: 1605
"\000\010" # Uses: 1582
"\026\000\000\000" # Uses: 1497
"\252\002\000\000" # Uses: 1506
"\002\313" # Uses: 1347
"\001\377" # Uses: 1397
"?\007\000\000\000\000\000\000" # Uses: 1258
"~\377\377\377\377\377\377\370" # Uses: 1276
"\007p" # Uses: 1301
"\020\000" # Uses: 1274
"\001\000\000\000\000\000\000\023" # Uses: 1190
"\377\000\000\000\000\000\000\000" # Uses: 1180
"\000\000\001\222" # Uses: 1213
"\024\000\000\000" # Uses: 849
"\376\377\377\374" # Uses: 711
"\010\000\000\000" # Uses: 665
"QT2\015\272\374\025\021\346\251\350{]\325\343\\\027\231\266G" # Uses: 515
"\200\377\377\377\377\377\377\370" # Uses: 438
"\353\242_\025iJ#\316\\S\211\254\002<\245E\243N%{" # Uses: 463
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \207m\206\235&^\315\267GBsC\022\2269n\370\247\216m\252\312,\265\0024\244\022\332\037b\007" # Uses: 295
"\000\000\375\320" # Uses: 238
"\377\376" # Uses: 177
###### End of recommended dictionary. ######
Done 12228890 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.eHOsdKT0j7 corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.OZGaUex9dD corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\020\000\000\000\000\000\000\000" # Uses: 22749
"\000\000\001\271" # Uses: 22818
"\003\000\000\000" # Uses: 22671
"\340\004\000\000\000\000\000\000" # Uses: 22350
"U\035\021" # Uses: 22877
"U\035%" # Uses: 23332
"\302\001\000\000" # Uses: 22987
"\000\004" # Uses: 23121
"\377\377\377\027" # Uses: 22665
"U\035\037" # Uses: 22913
"\377\377\377\012" # Uses: 23000
"\377\377\377\002" # Uses: 22750
"\376\377\377\377\377\377\377\177" # Uses: 22558
"\017\000\000@" # Uses: 22974
"\377\000" # Uses: 23097
"\377\377\377\377\377\377\377\000" # Uses: 22646
"\377\377\377\377\377\377\377Y" # Uses: 22524
"\377\177" # Uses: 23301
"J\324#\023\000\000\000\000" # Uses: 22729
".\000\000\000\000\000\000\000" # Uses: 22448
"+\006\001" # Uses: 22838
"\000\000\000\000\000\000\000\004" # Uses: 22599
"!\000\000\020" # Uses: 22518
"\005\000" # Uses: 23022
"\377\377\377\377\022$\247[" # Uses: 22414
" \000\000\020" # Uses: 22895
"\002\000\000\000\000\000\000\000" # Uses: 22254
"U\035\027" # Uses: 22531
"U\035\032" # Uses: 22964
"\377\377\004Z" # Uses: 22767
"\000\000\000\016" # Uses: 22649
"\000\270" # Uses: 22927
";\000\000\000\000\000\000\000" # Uses: 22614
"U\035 " # Uses: 22224
"*\206H\206\367\015\001\011" # Uses: 22329
"UUUUUUU\001" # Uses: 22130
"\240\000\000\000" # Uses: 22445
"\253,)\023\000\000\000\000" # Uses: 22289
"\201\000\000\002" # Uses: 22291
"\005\000\000\000\000\000\000\000" # Uses: 21944
"\024\000\000\000" # Uses: 22380
"\000\000\000\000" # Uses: 22333
"Q\035\016" # Uses: 22248
"\001\000\000\000\000\000\001\254" # Uses: 22191
"\200\000\000\002" # Uses: 22203
"\001\000\000\000\023'\000\373" # Uses: 21832
"4\000\000\000\000\000\000\000" # Uses: 21768
"\000\000\000\000\000\000\000\200" # Uses: 21460
"\376\377\377\377\377\377\377\377" # Uses: 21643
"\006\000\000\240" # Uses: 21816
"T\000\000\000\000\000\000\000" # Uses: 21610
"U\005\021" # Uses: 22194
"\017\000\000\000\000\000\000\000" # Uses: 21342
"\000\001\000\000" # Uses: 21368
"\377\026" # Uses: 21320
"\273\200&\023\000\000\000\000" # Uses: 20718
"\004\000\000\000" # Uses: 20796
"\021\000" # Uses: 20614
"\001\000\000\000\000\000\000\034" # Uses: 19706
"\240\000\000\004" # Uses: 19042
"\000\000\000\002" # Uses: 16306
"/\000\000\000\000\000\000\000" # Uses: 16040
"\377\377\377\377\377\377\377\001" # Uses: 15734
"U\035\011" # Uses: 14894
"\014\000\000\000\000\000\000\000" # Uses: 13775
"\002\001" # Uses: 13767
"\377\377\377\377" # Uses: 13634
"s\000\000\000\000\000\000\000" # Uses: 11108
"\177\000\000\010" # Uses: 10409
"\377\377\377\003" # Uses: 10304
"\177\377\377\377\377\377\377\370" # Uses: 10131
"\026\000" # Uses: 10048
"\377\377\377\001" # Uses: 9981
"\003\000\000\000\000\000\000\000" # Uses: 9869
"\201\000\000\000\000\000\000\000" # Uses: 9468
"+\006\001\004\001\2023\025" # Uses: 8902
"\005\000\000\200" # Uses: 5295
"_\000\000\017" # Uses: 1614
###### End of recommended dictionary. ######
Done 26957676 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.OZGaUex9dD corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.XsiW1WeRBP corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\007" # Uses: 19370
"\376\377\377\377\377\377\377\377" # Uses: 19092
"l\000\000\000" # Uses: 18920
"r\000\000\000" # Uses: 19186
"\377\377" # Uses: 19174
"\000\000\377\376" # Uses: 19201
"\377\377\377\377\377\377\377\002" # Uses: 19031
"\002\000\000\000\000\000\000\000" # Uses: 19033
"\001\000\000\000" # Uses: 19165
"z\001\000\000\000\000\000\000" # Uses: 19167
"\022\000\000\200" # Uses: 19159
"w\000\000\000\000\000\000\000" # Uses: 18916
"\014\000\000\000\000\000\000\000" # Uses: 18922
"\200\000" # Uses: 19262
"U\000\000\000\000\000\000\000" # Uses: 19381
"\375\377" # Uses: 19290
"\006UUUUUUU" # Uses: 19123
"\004\000\000\000\000\000\000\000" # Uses: 18871
"\252\252\252\252\252\252\252\012" # Uses: 18933
"Zw\331 \000\000\000\000" # Uses: 18831
"\374\320" # Uses: 18791
"\321\375\000\000" # Uses: 19323
"\001\000\000\000\000\000\000x" # Uses: 18999
"\177\000\000\000" # Uses: 19009
"\013\000\000\000\000\000\000\000" # Uses: 19070
"\000\000\375\320" # Uses: 19358
"\375\320" # Uses: 19165
"\330\000\000\000\000\000\000\000" # Uses: 18943
"\015\000\000\000\000\000\000\000" # Uses: 19125
"\022\000" # Uses: 19033
"L\000\000\000\000\000\000\000" # Uses: 18733
"\000\000\000\207" # Uses: 19185
"\001x" # Uses: 19132
"\000\000\000\000\000\000\000\320" # Uses: 18689
"\001\000\000\000\000\000\000\000" # Uses: 18757
"\001\000\000\200" # Uses: 18984
"(\000\000\000\000\000\000\000" # Uses: 18699
"\003\006" # Uses: 19057
"\377\377\377\377" # Uses: 18959
"\001\000\000\000\000\000\000\003" # Uses: 18578
"\000\377" # Uses: 18855
"\177\000" # Uses: 19154
"\006\000\000\000\000\000\000\000" # Uses: 18822
"\023\000" # Uses: 18924
"\000\000\000\000\000\000\000\003" # Uses: 18696
"\001\000\000\023" # Uses: 18876
"\377\177" # Uses: 18841
"\001\000\000k" # Uses: 18825
"\377\377\377\377\377\377\377&" # Uses: 18583
"\377\377\377\377\377\377\377\004" # Uses: 18552
"X\000\000\000" # Uses: 18583
"\321\375" # Uses: 18439
"\344\000\000\000\000\000\000\000" # Uses: 18162
"\000\000\000E" # Uses: 18036
"\000\000\000\000\000\000\000\015" # Uses: 18041
"\011\000\000\000\000\000\000\000" # Uses: 17950
"\000r" # Uses: 17784
"\021\000" # Uses: 17891
"\001\000\000m" # Uses: 17497
"TUUUUUU\005" # Uses: 17207
"\024\000\000\000" # Uses: 17020
"\001\000\000\000\000\000\001*" # Uses: 16683
"\026\000\000\000\000\000\000\000" # Uses: 16978
"\227\000\000\000\000\000\000\000" # Uses: 16380
"\317\375\000\000" # Uses: 16397
"\377\377\377\005" # Uses: 15791
"\220\000" # Uses: 16003
"\001\000" # Uses: 14701
"\"\001\000\000\000\000\000\000" # Uses: 13855
"b\000" # Uses: 13027
"\000\000\000\200" # Uses: 12053
"\004UUUUUUU" # Uses: 11940
"\001\024" # Uses: 10542
"L\000" # Uses: 10487
"\000\024" # Uses: 9699
"\025\000\000\000" # Uses: 1618
"\001\000\000\000\000\000\000\004" # Uses: 1263
"\023\000\000\000" # Uses: 417
###### End of recommended dictionary. ######
Done 17723820 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.XsiW1WeRBP corpus/parse_name`
```

