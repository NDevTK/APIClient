# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 98d63c5700f68594d93d6b44540bfc634eb06e99
run: https://github.com/NDevTK/APIClient/actions/runs/51162773538 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 19
```
  Downloaded tempfile v3.27.0
  Downloaded clap v4.6.1
  Downloaded serde_core v1.0.228
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded thiserror v2.0.18
  Downloaded getrandom v0.4.2
  Downloaded proc-macro2 v1.0.106
  Downloaded serde v1.0.228
  Downloaded rayon-core v1.13.0
  Downloaded serde_derive v1.0.228
  Downloaded indexmap v2.14.0
  Downloaded memchr v2.8.0
  Downloaded serde_json v1.0.150
  Downloaded clap_builder v4.6.0
  Downloaded hashbrown v0.17.1
  Downloaded rayon v1.12.0
  Downloaded winnow v1.0.3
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
   Compiling camino v1.2.2
   Compiling getrandom v0.4.2
   Compiling is_terminal_polyfill v1.70.2
   Compiling serde_json v1.0.150
   Compiling rustix v1.1.4
   Compiling thiserror v2.0.18
   Compiling anstyle-query v1.1.5
   Compiling serde v1.0.228
   Compiling rayon-core v1.13.0
   Compiling colorchoice v1.0.5
   Compiling anstyle v1.0.14
   Compiling crossbeam-deque v0.8.6
   Compiling anstream v1.0.0
   Compiling memchr v2.8.0
   Compiling semver v1.0.28
   Compiling clap_lex v1.1.0
   Compiling heck v0.5.0
   Compiling itoa v1.0.18
   Compiling bitflags v2.11.1
   Compiling current_platform v0.2.0
   Compiling linux-raw-sys v0.12.1
   Compiling cfg-if v1.0.4
   Compiling winnow v1.0.3
   Compiling anyhow v1.0.102
   Compiling strsim v0.11.1
   Compiling clap_builder v4.6.0
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling either v1.16.0
   Compiling once_cell v1.21.4
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling tempfile v3.27.0
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 18.05s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.4EMb86WpAu corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 206
```
"\000\000\000\022" # Uses: 332
"\376\377\377\377\377\377\377\353" # Uses: 320
"\377\377\377\377\377\377\377\001" # Uses: 327
"\005\000\000\000\000\000\000\000" # Uses: 289
"\254\025\000\000\000\000\000\000" # Uses: 321
"\262\001\000\000\000\000\000\000" # Uses: 321
";\000\000\000\000\000\000\000" # Uses: 269
"\000\000\000\000\000\000\001f" # Uses: 297
"\006\000\000\000" # Uses: 254
"+\001\000\000" # Uses: 294
"\000\000\000\007" # Uses: 254
"\013\014\000\000\000\000\000\000" # Uses: 283
"\267\000\000\000\000\000\000\000" # Uses: 266
"\377\377\377\357" # Uses: 268
"\377\007" # Uses: 250
"I\000\000\000\000\000\000\000" # Uses: 284
"\321\002\000\000" # Uses: 279
"\001\000\000\000\000\000\000\315" # Uses: 254
"\001\000\001\005" # Uses: 245
"\377?\000\000" # Uses: 233
"\377\377\377\037" # Uses: 245
"\020\377\377\377\377\377\377\377" # Uses: 267
"\011\002\000\000\000\000\000\000" # Uses: 252
"\271\001\000\000\000\000\000\000" # Uses: 272
"\000\020\000\000" # Uses: 253
"\000\011" # Uses: 244
"\001\000\004\000" # Uses: 192
"\001\000\000#" # Uses: 224
"\000\000\000\000\000\000\007\320" # Uses: 213
"\003\000\000\000" # Uses: 172
"\027\000" # Uses: 217
"\001\000@\000" # Uses: 192
"\017\000\000\000" # Uses: 211
"\001\000\000\000\000\000\000\012" # Uses: 214
"\001\000\000\000\000\000\000\033" # Uses: 214
".\000\000\000\000\000\000\000" # Uses: 202
"\000\000\000\000\000\000\0014" # Uses: 198
"\001\001\000\000" # Uses: 198
"\000\000\000\000\000\000\001\271" # Uses: 204
"\001\030" # Uses: 181
"\001\000\000\000\000\000\000\351" # Uses: 175
"&\000\000\000\000\000\000\000" # Uses: 180
"\377\377\377\377\377\377\000\250" # Uses: 194
"@\000" # Uses: 164
"\000\000\000\000\000\000\000\021" # Uses: 186
"\001\000\000\011" # Uses: 142
"\377\377\377\377\377\377\377\365" # Uses: 194
"\002\002\000\000" # Uses: 181
"w\002\000\000\000\000\000\000" # Uses: 160
"\312\000\000\000\000\000\000\000" # Uses: 156
"\377\006" # Uses: 159
"\001\000\000\000\000\000\015\302" # Uses: 143
"\346\001" # Uses: 161
"\377\377\377\006" # Uses: 133
"\000\000\000\000\000\000\000\017" # Uses: 144
"\000\000\000\000\000\000\000." # Uses: 149
"\001\000\000\000\000\000\000\321" # Uses: 144
"\024\000\000\000" # Uses: 131
"\377\007\000\000" # Uses: 127
"\000\000\000\000\000\000\000\035" # Uses: 105
"\000\000\000\000\000\000\014\014" # Uses: 87
"\000\030" # Uses: 106
"\357\377\377\377" # Uses: 89
"\375\017\000\000\000\000\000\000" # Uses: 107
"\011\000" # Uses: 60
"\334\000\000\000\000\000\000\000" # Uses: 58
"i.\002\000\000\000\000\000" # Uses: 80
"\022\000" # Uses: 78
"7\004\000\000\000\000\000\000" # Uses: 75
"\001\000\000\000\000\026\357>" # Uses: 49
"\001\000" # Uses: 36
" \000\000\000\000\000\000\000" # Uses: 41
"\020\000\000\000" # Uses: 24
"\015\000" # Uses: 27
"^\000\000\000\000\000\000\000" # Uses: 27
"\001\000\000\000\000\000\000\022" # Uses: 16
"\377\377\377\377\377\377\002K" # Uses: 9
"\001\000\002\320" # Uses: 11
###### End of recommended dictionary. ######
Done 595810 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.4EMb86WpAu corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.E5YfTxvbqE corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 121
```
"\277\000?\212" # Uses: 1835
"\377\177" # Uses: 1811
"!\000\000\020" # Uses: 1755
"\000\000\000\000" # Uses: 1679
" \000\000\020" # Uses: 1804
"\001\000\000\000\000\000\000\024" # Uses: 1773
"\240\000\000\023" # Uses: 1704
"\023\000\000\000" # Uses: 1744
"\377\377\377\272" # Uses: 1761
"\377\377\377\012" # Uses: 1749
"\000\351" # Uses: 1749
"U\035\332" # Uses: 1795
"\022\000" # Uses: 1751
"\377\377\377\375" # Uses: 1695
"\000\000\000\000\000\000\000\035" # Uses: 1648
"\006\000" # Uses: 1705
"\016\000\000@" # Uses: 1724
"\036\000\000\000" # Uses: 1664
"\376\377\377\371" # Uses: 1618
"\377\377\377\377\377\377\005\262" # Uses: 1637
"!\000\000\013" # Uses: 1593
"\217\003\000\000\000\000\000\000" # Uses: 1541
"\004\000\000\200" # Uses: 1527
"\377\377\377\370" # Uses: 1491
"\000\000\000\000\000\000\000\012" # Uses: 1565
"\377\377\377\023" # Uses: 1627
"\000\001\000\000" # Uses: 1567
"\377\005" # Uses: 1529
"\003e" # Uses: 1468
"\000\000\000\000\000\000\000\002" # Uses: 1548
"\377\377\377\377" # Uses: 1521
"\030\001\000\000\000\000\000\000" # Uses: 1501
"'\011\000\000\000\000\000\000" # Uses: 1520
"1\0220\020\006\003U\004\003\014\011bogusroot" # Uses: 1475
"\016\000\000\000\000\000\000\000" # Uses: 1465
"\001\000\000\003" # Uses: 1376
"\013\000\000\000\000\000\000\000" # Uses: 1412
"\001\200" # Uses: 1370
"U\035'" # Uses: 1360
"\000\003" # Uses: 1335
"\001\000\000\000\000\000\0035" # Uses: 1202
"\000\000\000\376" # Uses: 1284
"%\000" # Uses: 1250
"\376\377\377\372" # Uses: 1194
"\377\377\377\326" # Uses: 1150
":\000\000\000\000\000\000\000" # Uses: 1123
"\377\377\377\377\377\377\377\003" # Uses: 1171
"\001\000\000\000\000\000\001\024" # Uses: 1111
"\002\000\000\000\000\000\000\000" # Uses: 1066
"\020\000" # Uses: 1012
"\000\000\000\012" # Uses: 963
"0\015\006\011*\206H\206\367\015\001\001\012\005\000" # Uses: 997
"U\035)" # Uses: 977
"\021\000\000 " # Uses: 940
"\367\377\377\377" # Uses: 866
"\235\003\000\000\000\000\000\000" # Uses: 951
"\025\000\000@" # Uses: 839
"\200\000" # Uses: 786
"0\015\006\000\001\000\000\206\367\015\001\001\013\005\000" # Uses: 709
"\014\000\000\000\000\000\000\000" # Uses: 697
"rD6/\2112<\037E\005\000\321H\266\217\003z\001R8" # Uses: 634
"\001\000\000\000\000\000\000\025" # Uses: 420
"\016\000\000\000" # Uses: 433
"<\000\000\000" # Uses: 389
"\024\000" # Uses: 390
"0\015\006\011*AH\206\367\015\001\001\013\005\000" # Uses: 413
"?\000\000\032" # Uses: 409
"\000\000\000\003" # Uses: 418
"\006\000\000\000" # Uses: 416
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \202\210p\010@\324\252\236Jjc\035\325\351.\231\251\260\367i\002\253\270,\370\357\007\351\314\353\016\271" # Uses: 378
"\377\377\377\377\377\377\377\031" # Uses: 386
"\023\001\000\000\000\000\000\000" # Uses: 372
"\177\000\000\000" # Uses: 309
"\027\000" # Uses: 237
"\001\000\000\020" # Uses: 187
"\377\377\377\377\377\377\377\001" # Uses: 193
"\000\000\000\200" # Uses: 103
"\000\000\000\000\000\000\000\006" # Uses: 49
###### End of recommended dictionary. ######
Done 3953133 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.E5YfTxvbqE corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.acifUX5NeG corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 121
```
#53804891	REDUCE cov: 444 ft: 903 corp: 242/11069b lim: 4096 exec/s: 543483 rss: 43Mb L: 10/179 MS: 3 PersAutoDict-CMP-EraseBytes- DE: "\001\000\000\000"-"\"\003"-
#55159932	NEW    cov: 444 ft: 905 corp: 243/11110b lim: 4096 exec/s: 540783 rss: 43Mb L: 41/179 MS: 1 ChangeByte-
#55455205	REDUCE cov: 444 ft: 905 corp: 243/11109b lim: 4096 exec/s: 538400 rss: 43Mb L: 6/179 MS: 3 CopyPart-EraseBytes-ChangeBit-
#55854372	REDUCE cov: 444 ft: 905 corp: 243/11108b lim: 4096 exec/s: 542275 rss: 43Mb L: 90/179 MS: 2 ChangeBinInt-EraseBytes-
#56453574	NEW    cov: 445 ft: 907 corp: 244/11116b lim: 4096 exec/s: 537653 rss: 43Mb L: 8/179 MS: 2 CMP-CopyPart- DE: "\000\000"-
#57239494	REDUCE cov: 445 ft: 907 corp: 244/11115b lim: 4096 exec/s: 539995 rss: 43Mb L: 24/179 MS: 5 ChangeByte-ChangeBit-InsertByte-EraseBytes-ChangeBit-
#57401977	REDUCE cov: 445 ft: 907 corp: 244/11114b lim: 4096 exec/s: 541528 rss: 43Mb L: 11/179 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#57489609	NEW    cov: 445 ft: 908 corp: 245/11209b lim: 4096 exec/s: 537286 rss: 43Mb L: 95/179 MS: 2 ChangeByte-CrossOver-
#60306297	NEW    cov: 445 ft: 909 corp: 246/11304b lim: 4096 exec/s: 538449 rss: 43Mb L: 95/179 MS: 3 ChangeASCIIInt-ChangeByte-CMP- DE: "\003*"-
#60721404	REDUCE cov: 445 ft: 909 corp: 246/11301b lim: 4096 exec/s: 537357 rss: 43Mb L: 16/179 MS: 2 EraseBytes-ChangeBinInt-
#60933465	REDUCE cov: 445 ft: 909 corp: 246/11299b lim: 4096 exec/s: 539234 rss: 43Mb L: 14/179 MS: 1 EraseBytes-
#61024792	REDUCE cov: 445 ft: 909 corp: 246/11298b lim: 4096 exec/s: 535305 rss: 43Mb L: 13/179 MS: 2 EraseBytes-CopyPart-
#61498571	REDUCE cov: 445 ft: 909 corp: 246/11294b lim: 4096 exec/s: 534770 rss: 43Mb L: 9/179 MS: 4 ShuffleBytes-CrossOver-EraseBytes-CrossOver-
#61580618	REDUCE cov: 445 ft: 909 corp: 246/11292b lim: 4096 exec/s: 535483 rss: 43Mb L: 7/179 MS: 2 ChangeBinInt-EraseBytes-
#61897588	REDUCE cov: 445 ft: 909 corp: 246/11289b lim: 4096 exec/s: 538239 rss: 43Mb L: 22/179 MS: 5 EraseBytes-ChangeBit-CopyPart-CopyPart-ChangeBinInt-
#61963505	REDUCE cov: 445 ft: 909 corp: 246/11288b lim: 4096 exec/s: 534168 rss: 43Mb L: 6/179 MS: 2 CrossOver-EraseBytes-
#61968573	REDUCE cov: 445 ft: 909 corp: 246/11286b lim: 4096 exec/s: 534211 rss: 43Mb L: 20/179 MS: 3 CrossOver-EraseBytes-EraseBytes-
#62068606	REDUCE cov: 445 ft: 909 corp: 246/11285b lim: 4096 exec/s: 535074 rss: 43Mb L: 19/179 MS: 3 ChangeBit-InsertByte-EraseBytes-
#62456637	REDUCE cov: 445 ft: 909 corp: 246/11283b lim: 4096 exec/s: 538419 rss: 43Mb L: 17/179 MS: 1 EraseBytes-
#64511787	DONE   cov: 445 ft: 909 corp: 246/11283b lim: 4096 exec/s: 533155 rss: 43Mb
###### Recommended dictionary. ######
"N\000\000\000\000\000\000\000" # Uses: 111369
"\377\377" # Uses: 114032
"\377\377\377\377\377\377\377\024" # Uses: 111794
"\000\000\000\000\000\000\000\000" # Uses: 111032
"\001\000\000\000" # Uses: 112986
"\000\000\000\000\000\000\000K" # Uses: 111561
"\001\000\000\000\000\000\000\000" # Uses: 112000
"*\004" # Uses: 113780
"\000\005" # Uses: 113946
"\035\000\000\000" # Uses: 113785
"\377\377\377\377\377\377\377\377" # Uses: 110958
"\200\000\000\001" # Uses: 113441
"\277\000\000*" # Uses: 113647
"O\000\000\000\000\000\000\000" # Uses: 110820
"\001\000\000\000\000\000\000\003" # Uses: 111061
"\017\000\000 " # Uses: 113298
"\020\000" # Uses: 112886
"!\000\000\020" # Uses: 113222
"(\000\000\000\000\000\000\000" # Uses: 111848
"\313\377\375\317" # Uses: 112650
"\001\000\000\000\000\000\000\005" # Uses: 111140
"*C" # Uses: 113547
")\375" # Uses: 113846
"\007\000" # Uses: 113400
"\001\000" # Uses: 113021
"*$" # Uses: 113286
"*\005" # Uses: 113812
"\377\377\377\377" # Uses: 112912
"\001\014" # Uses: 114156
"\001\000\000\000\000\000\000\025" # Uses: 111013
"\"0" # Uses: 113347
"*\367" # Uses: 113094
"\001\000\000\000\000\000\001;" # Uses: 110868
"*\357" # Uses: 112537
"\203\000\000\000\000\000\000\000" # Uses: 111241
"\001\000\000\200" # Uses: 112311
"\002\000\000\000" # Uses: 112429
"\015\000\000\000\000\000\000\000" # Uses: 109640
"\002\004" # Uses: 112262
"\031\000" # Uses: 111778
"\007\000\000\000" # Uses: 110923
"*\226" # Uses: 106959
"\003\000\000\000\000\000\000\000" # Uses: 94332
"\373\004" # Uses: 92362
"\004\000\000\000" # Uses: 86133
"\024\000\000@" # Uses: 80420
"\013\000\000\000" # Uses: 79273
"*5" # Uses: 74544
"\"\003" # Uses: 74478
"*\342" # Uses: 65734
"\001\000\000\001" # Uses: 52720
"*\003" # Uses: 52593
"\377\377\377\005" # Uses: 38607
"\377\377\377S" # Uses: 35861
"_\000\001\005" # Uses: 20582
"\000\000" # Uses: 12292
"\003*" # Uses: 6522
###### End of recommended dictionary. ######
Done 64511787 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.acifUX5NeG corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.joDifZoaQY corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\017" # Uses: 5157
"U\035\034" # Uses: 5218
"\000\000\000\377" # Uses: 5184
"\013\000" # Uses: 5153
"\034\000\000\000\000\000\000\000" # Uses: 5209
"\377\377\377\364" # Uses: 5173
"\012\000\000\000" # Uses: 5210
"\003\000\000\000\000\000\000\000" # Uses: 5163
"a\000\000\000\000\000\000\000" # Uses: 4924
"\001\003" # Uses: 5031
"\231\000\000\000" # Uses: 5017
"\377\377\377\377\377\377\377\003" # Uses: 5060
"\025\000" # Uses: 4826
"\333\001" # Uses: 5054
"\002\000\000\000\000\000\000\000" # Uses: 4935
"\377&" # Uses: 4799
"\001\000\000\000\000\000\000\025" # Uses: 4805
"\377\377\377\027" # Uses: 4916
"\370\377\377\377\377\377\377\177" # Uses: 4813
"\001\000\000\000\000\000\000\004" # Uses: 4776
"\002\000\000\200" # Uses: 4766
"\350\000\000\000\000\000\000\000" # Uses: 4763
"\000\000\000\200" # Uses: 4808
"?\035\037" # Uses: 4656
"U\035%" # Uses: 4783
"\011\000\000\000\000\000\000\000" # Uses: 4594
"\000\004" # Uses: 4629
"\001\000\000\011" # Uses: 4734
"\037\000\000\020" # Uses: 4523
"U\035\021" # Uses: 4539
"\357\377\377\377" # Uses: 4433
"\377\377\377\377\377\377\377\012" # Uses: 4438
"\330\377\377\377" # Uses: 4467
"\316\001\000\000" # Uses: 4376
"\003\035\023" # Uses: 4552
"\007\002" # Uses: 4453
"\000\000\000\001" # Uses: 4440
"\001\000\000\000\000\000\000\015" # Uses: 4303
"\000\000\000\000\000\000\001\335" # Uses: 4345
"\377\377\377&" # Uses: 4216
"\377\377\377\377\377\011q9" # Uses: 4267
"\000\000\000\000\000\000\000S" # Uses: 4131
"\252\252\252\252\252\252\252\002" # Uses: 4094
"'\000" # Uses: 4191
"\377\377" # Uses: 4020
"\001\000\000\000\000\000\000\346" # Uses: 4079
"\200\000\000\002" # Uses: 3993
"\000\000\000\000\377\377\377\376" # Uses: 3830
"\001\000\000\200" # Uses: 3832
"\001\000\000\000\000\000\001\034" # Uses: 3806
"\377\377\377\377\377\377\037\240" # Uses: 3738
"\004\000" # Uses: 3621
"\002\000" # Uses: 3590
"\326\377\377\377" # Uses: 3625
"\352\000\000\000\000\000\000\000" # Uses: 3536
"\363\377\377\377" # Uses: 3611
"\001\000\000\000\000\000\000\006" # Uses: 3482
"\377\377\377\377\377\377)\206" # Uses: 3387
"I\003" # Uses: 3305
"\003\000\000\240" # Uses: 3407
"\000\000\000\000\000\000\000\201" # Uses: 3342
"\201\000\000\026" # Uses: 2918
"\377\377\377\326" # Uses: 2677
"U\035:" # Uses: 2527
"\000UUUUUUU" # Uses: 2389
"\331\001\000\000\000\000\000\000" # Uses: 2303
"z\000\000\000\000\000\000\000" # Uses: 1900
"\001\200" # Uses: 1911
"\210\000\000\000" # Uses: 1816
"\000\000\000\017" # Uses: 1725
"\033\000\000\000\000\000\000\000" # Uses: 1726
"\377\377\377\377\377\377\377\203" # Uses: 1243
"\034\000" # Uses: 1019
"\001\021" # Uses: 933
"\000\000\000\000\000\000\001\352" # Uses: 509
"\000\000\000\000\000\000\000\365" # Uses: 514
"\240\000\000\003" # Uses: 417
"\001\000\000\002" # Uses: 185
###### End of recommended dictionary. ######
Done 9119053 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.joDifZoaQY corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.eHVhnWvteX corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\007" # Uses: 7607
"\302\000\000\000\000\000\000\000" # Uses: 7799
"\000\000\000\000\000\000\000\202" # Uses: 7643
"=lockedSPKI" # Uses: 7574
"\006\000\000\000" # Uses: 7697
"C0ntentType" # Uses: 7555
"\377\377\377\377\377\377bn" # Uses: 7542
"\001\000\000\242" # Uses: 7276
"\210\000" # Uses: 7520
"i\001\000\000\000\000\000\000" # Uses: 7274
"\011\000" # Uses: 7117
"\375\377\377\377" # Uses: 7069
"\371\377\377\377" # Uses: 6986
"\267\000\000\000\000\000\000\000" # Uses: 7028
"\256\306e\000" # Uses: 6908
"\000\000\000\020" # Uses: 6903
"\377\377\377\377\377\377\377G" # Uses: 6895
"\012\000\000\000" # Uses: 6998
"\001\034" # Uses: 7009
"\015\000" # Uses: 6834
"\377\377\377\177\000\000\000\000" # Uses: 6701
"\376\377\377\177\000\000\000\000" # Uses: 7048
"m\000\000\000" # Uses: 6932
"\001\000)\361\234\020\237\023" # Uses: 6820
"NumPa" # Uses: 6728
"a\000\000\000\000\000\000\000" # Uses: 6651
"\000\000)\361\233\375\3573" # Uses: 6623
"\377\023" # Uses: 6599
"\315\356\2373\005W*g~\032l\202\334\036\002\243[\021\312\346\246\2043\214\2377\376\032\310\332\354#" # Uses: 6471
"\007\000" # Uses: 6639
"Limitsion" # Uses: 6594
"\010\000\000\000" # Uses: 6435
"\001\006" # Uses: 6450
"K\270\363[\241\341&\370\335\341\260\304 b^\330m\316a\247\275\332\333\336\251\253\245x\377\023\024^" # Uses: 6505
"\014\000\000\000" # Uses: 6592
"Sequerce" # Uses: 6435
"\023\000\000\000" # Uses: 6381
"\013\314\314\314" # Uses: 6359
"LimitedS" # Uses: 6476
"\341\000\000\000\000\000\000\000" # Uses: 6216
"\367\377\377\377" # Uses: 6310
"\243\030\373\233\361)\000\000" # Uses: 6084
"<\000\000\000\000\000\000\000" # Uses: 6091
"DeltaFrom" # Uses: 6304
"\000\003" # Uses: 6116
"\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\006\000\000\000\000\000\000\000\000\000\000\000\000\000" # Uses: 5975
"\210\000\000\000" # Uses: 6125
"\017\000" # Uses: 5793
"\001\012" # Uses: 5830
"\015\314\314\313" # Uses: 5581
"\000\000\000\000\000\000\000\031" # Uses: 5825
"I\000\000\000\000\000\000\000" # Uses: 5657
"BlogkedS" # Uses: 5448
"\000\000\000\026" # Uses: 5325
"\226\215\272i\373\377\025\2777b\010\2241\255\345\247\352\324\267\352\361\276p\002h\020\274W\321\306On" # Uses: 5195
"Se" # Uses: 5295
"dt\000\000\000\000\000\000" # Uses: 5306
"\306\001#N+\223%\334\222\343\352\272\301\226\000\260\264\231G\324\320M\214\231\323!'I>\240(\370" # Uses: 5046
"BlogkedSPKI" # Uses: 5001
"BlockedS" # Uses: 4952
"\000\000\000\005" # Uses: 4657
"D3VWL7Oa" # Uses: 4568
"\000\000\000\000\000\000\000\012" # Uses: 4466
"E\000\000\000\000\000\000\000" # Uses: 3861
"\237\377\377\377" # Uses: 3221
"n\000\000\000" # Uses: 3215
"\376\377\377\375" # Uses: 3082
"\001\000\000\000\000\000\000&" # Uses: 2661
"\224\000\000\000\000\000\000\000" # Uses: 1644
"\377\377\377\013" # Uses: 1259
"\001\000\000\000\000\000\000+" # Uses: 1036
"c\000\000\000\000\000\000\000" # Uses: 1059
"\000\000\000\014" # Uses: 893
"\000\000\000\367" # Uses: 943
"\377\377\377\377\377\377\3774" # Uses: 974
"LimitedSu" # Uses: 478
"\372\000\276\307=\331\227\225\337\021b\307\211\230p\004\302l\277\220\257M\264B\366b \336A5J\311" # Uses: 208
"4\000\000\000\000\000\000\000" # Uses: 205
###### End of recommended dictionary. ######
Done 19579858 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.eHVhnWvteX corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.bIMkJhsZer corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\027" # Uses: 3420
"1\313" # Uses: 3513
"\377\377\377\377\377\377\377\025" # Uses: 3325
"!\000\000\000" # Uses: 3397
"\000\000\000\000\000\000\000\012" # Uses: 3276
"\026\000\000\000" # Uses: 3266
"1\000\000\000" # Uses: 3219
"7\000\000\000\000\000\000\000" # Uses: 3247
"\375\377" # Uses: 3273
"5\316\000\000" # Uses: 3197
"\000\000\000\000\000\000\000\233" # Uses: 3191
"\022\000" # Uses: 3145
"4\241" # Uses: 3252
"\377\377\377\377\377\377\377\032" # Uses: 3000
"222\016" # Uses: 3154
"\015\202" # Uses: 3093
"94" # Uses: 3056
"\375\377\000\000" # Uses: 3102
"\014\000\000\000\000\000\000\000" # Uses: 2888
"\000\000\000\000\000\000\003K" # Uses: 2972
"\377\377\377\012" # Uses: 2912
"\012\000" # Uses: 2897
"82\000\000" # Uses: 2923
"\317\375" # Uses: 2960
"\000\370" # Uses: 2914
"\013\000\000\300" # Uses: 2848
"\001\000\000\000\000\000\000\036" # Uses: 2681
"\000\000\000\000\000\000\000\034" # Uses: 2635
"\000\377" # Uses: 2764
"\001\000\000\000\000\000\000\004" # Uses: 2736
"\0138" # Uses: 2637
"\000\000" # Uses: 2721
"\320\375" # Uses: 2752
"\204\000\000\000\000\000\000\000" # Uses: 2519
"\374\320" # Uses: 2631
"\001\000\000\000\000\000\000\006" # Uses: 2544
"\031\000\000\000\000\000\000\000" # Uses: 2466
"\316\377\377\203" # Uses: 2445
"39" # Uses: 2474
"/0" # Uses: 2363
"\001\000\000\000\000\000\000\011" # Uses: 2356
"\001\000\000\000\000\000\000\003" # Uses: 2266
"\377\377\374\320" # Uses: 2287
"\377\377\377\377\377\377\377\007" # Uses: 2161
"\377\377\377\377\377\377\377\002" # Uses: 1893
"\001\000\000\000\000\000\000\001" # Uses: 1858
"\000\000\000\000\000\000\002[" # Uses: 1892
"\301\000\000\027" # Uses: 1811
"\377\377\377\377\377\377\377\030" # Uses: 1757
"\004\000\000\000\000\000\000\000" # Uses: 1735
"\3140\000\000" # Uses: 1719
"\001\000\000\000\000\000\000\002" # Uses: 1677
"\000\000\377\376" # Uses: 1781
"?\000\000\024" # Uses: 1655
"\200\000" # Uses: 1635
"\024\000\000\000\000\000\000\000" # Uses: 1524
"[\002\000\000" # Uses: 1364
"\375\320" # Uses: 1296
"\001\000\000\000\000\000\000\020" # Uses: 1285
"\001\000\376\377" # Uses: 1315
"\0021\000\000" # Uses: 1114
"60" # Uses: 1096
"\033\000\000\000\000\000\000\000" # Uses: 997
"\001\000\000\000\000\000\000\010" # Uses: 816
"\000\000\000\000\000\000\000r" # Uses: 764
"\000\000\375\360" # Uses: 796
"30\000\000" # Uses: 788
".\000\000\000\000\000\000\000" # Uses: 812
"\036\006" # Uses: 720
"\010\000\000\000\000\000\000\000" # Uses: 633
"\377\377\377o" # Uses: 634
"\000\000\000\000\000\000\000\001" # Uses: 468
"84" # Uses: 329
"\000\000\000\000\000\000\000?" # Uses: 287
"\000\020" # Uses: 312
"\000\000\000\000\000\000\0000" # Uses: 272
"\000\000\000\200" # Uses: 252
"\001\000\000\000\000\000\001\250" # Uses: 136
###### End of recommended dictionary. ######
Done 5326074 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.bIMkJhsZer corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.0uouqkccLy corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 59
```
#1677676	NEW    cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29432 rss: 43Mb L: 106/580 MS: 1 ShuffleBytes-
#1677783	REDUCE cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29434 rss: 43Mb L: 23/580 MS: 2 InsertRepeatedBytes-EraseBytes-
#1677791	REDUCE cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29434 rss: 43Mb L: 16/580 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#1677950	REDUCE cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29437 rss: 43Mb L: 32/580 MS: 4 CMP-ChangeASCIIInt-ChangeByte-EraseBytes- DE: "\006\000"-
#1678018	REDUCE cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29438 rss: 43Mb L: 83/580 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "1\016\000\000\000sh"-
#1678050	REDUCE cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29439 rss: 43Mb L: 13/580 MS: 2 CMP-EraseBytes- DE: "2048::1"-
#1678053	REDUCE cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29439 rss: 43Mb L: 290/580 MS: 3 ChangeASCIIInt-EraseBytes-ShuffleBytes-
#1678158	REDUCE cov: 2059 ft: 13159 corp: 3069/358Kb lim: 585 exec/s: 29441 rss: 43Mb L: 64/580 MS: 5 ChangeBit-ChangeBit-ShuffleBytes-ShuffleBytes-EraseBytes-
#1678445	NEW    cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29446 rss: 43Mb L: 520/580 MS: 2 ShuffleBytes-CopyPart-
#1678800	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29452 rss: 43Mb L: 534/575 MS: 5 ChangeBit-ShuffleBytes-ChangeBit-InsertByte-EraseBytes-
#1678826	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29453 rss: 43Mb L: 28/575 MS: 1 EraseBytes-
#1678952	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29455 rss: 43Mb L: 22/575 MS: 1 EraseBytes-
#1678973	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29455 rss: 43Mb L: 407/575 MS: 1 EraseBytes-
#1678979	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29455 rss: 43Mb L: 30/575 MS: 1 EraseBytes-
#1679240	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29460 rss: 43Mb L: 411/575 MS: 1 EraseBytes-
#1679322	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29461 rss: 43Mb L: 25/575 MS: 2 InsertByte-EraseBytes-
#1679593	REDUCE cov: 2059 ft: 13160 corp: 3070/358Kb lim: 585 exec/s: 29466 rss: 43Mb L: 82/575 MS: 1 EraseBytes-
#1679810	NEW    cov: 2059 ft: 13161 corp: 3071/359Kb lim: 585 exec/s: 29470 rss: 43Mb L: 502/575 MS: 2 ChangeASCIIInt-PersAutoDict- DE: "lho"-
#1679823	REDUCE cov: 2059 ft: 13161 corp: 3071/359Kb lim: 585 exec/s: 29470 rss: 43Mb L: 35/575 MS: 3 ChangeBit-PersAutoDict-EraseBytes- DE: "160.01."-
	NEW_FUNC[1/1]: 0x559f2a1e7c31
#1679829	REDUCE cov: 2087 ft: 13196 corp: 3072/359Kb lim: 585 exec/s: 29470 rss: 43Mb L: 328/575 MS: 1 InsertRepeatedBytes-
#1679967	REDUCE cov: 2087 ft: 13199 corp: 3073/360Kb lim: 585 exec/s: 29473 rss: 43Mb L: 536/575 MS: 3 ChangeBinInt-ChangeByte-CopyPart-
#1680019	REDUCE cov: 2087 ft: 13199 corp: 3073/360Kb lim: 585 exec/s: 29474 rss: 43Mb L: 136/575 MS: 2 ChangeBit-EraseBytes-
#1680056	REDUCE cov: 2087 ft: 13199 corp: 3073/360Kb lim: 585 exec/s: 29474 rss: 43Mb L: 46/575 MS: 2 ChangeBit-EraseBytes-
#1680288	REDUCE cov: 2087 ft: 13199 corp: 3073/360Kb lim: 585 exec/s: 29478 rss: 43Mb L: 31/575 MS: 2 CrossOver-EraseBytes-
#1680300	REDUCE cov: 2087 ft: 13199 corp: 3073/360Kb lim: 585 exec/s: 29478 rss: 43Mb L: 144/575 MS: 2 ShuffleBytes-EraseBytes-
#1680306	NEW    cov: 2090 ft: 13217 corp: 3074/360Kb lim: 585 exec/s: 29479 rss: 43Mb L: 266/575 MS: 1 ChangeBinInt-
#1680506	REDUCE cov: 2090 ft: 13218 corp: 3075/360Kb lim: 585 exec/s: 29482 rss: 43Mb L: 218/575 MS: 5 InsertRepeatedBytes-CrossOver-ChangeBit-CopyPart-CrossOver-
#1680831	REDUCE cov: 2090 ft: 13218 corp: 3075/360Kb lim: 585 exec/s: 29488 rss: 43Mb L: 44/575 MS: 5 ShuffleBytes-ChangeByte-CrossOver-CMP-EraseBytes- DE: "2st"-
#1680837	REDUCE cov: 2090 ft: 13218 corp: 3075/360Kb lim: 585 exec/s: 29488 rss: 43Mb L: 154/575 MS: 1 EraseBytes-
#1680937	REDUCE cov: 2090 ft: 13218 corp: 3075/360Kb lim: 585 exec/s: 29490 rss: 43Mb L: 400/575 MS: 5 ShuffleBytes-InsertRepeatedBytes-CopyPart-EraseBytes-CopyPart-
#1681088	REDUCE cov: 2090 ft: 13218 corp: 3075/360Kb lim: 585 exec/s: 29492 rss: 43Mb L: 87/575 MS: 1 EraseBytes-
#1681250	NEW    cov: 2090 ft: 13219 corp: 3076/361Kb lim: 585 exec/s: 29495 rss: 43Mb L: 584/584 MS: 2 ChangeBinInt-CopyPart-
#1681321	REDUCE cov: 2090 ft: 13219 corp: 3076/361Kb lim: 585 exec/s: 29496 rss: 43Mb L: 18/584 MS: 1 EraseBytes-
#1681388	REDUCE cov: 2090 ft: 13219 corp: 3076/361Kb lim: 585 exec/s: 29498 rss: 43Mb L: 187/584 MS: 2 ShuffleBytes-EraseBytes-
#1681424	REDUCE cov: 2090 ft: 13221 corp: 3077/361Kb lim: 585 exec/s: 29498 rss: 43Mb L: 434/584 MS: 1 CopyPart-
#1681441	REDUCE cov: 2090 ft: 13221 corp: 3077/361Kb lim: 585 exec/s: 29498 rss: 43Mb L: 264/584 MS: 2 ShuffleBytes-EraseBytes-
#1681527	REDUCE cov: 2090 ft: 13221 corp: 3077/361Kb lim: 585 exec/s: 29500 rss: 43Mb L: 30/584 MS: 1 EraseBytes-
#1681682	REDUCE cov: 2090 ft: 13222 corp: 3078/361Kb lim: 585 exec/s: 28994 rss: 43Mb L: 417/584 MS: 5 PersAutoDict-InsertRepeatedBytes-InsertByte-CopyPart-CopyPart- DE: "\000f"-
#1681734	REDUCE cov: 2090 ft: 13222 corp: 3078/361Kb lim: 585 exec/s: 28995 rss: 43Mb L: 192/584 MS: 2 InsertRepeatedBytes-EraseBytes-
#1681895	REDUCE cov: 2090 ft: 13222 corp: 3078/361Kb lim: 585 exec/s: 28998 rss: 43Mb L: 65/584 MS: 1 EraseBytes-
#1682143	REDUCE cov: 2090 ft: 13222 corp: 3078/361Kb lim: 585 exec/s: 29002 rss: 43Mb L: 290/584 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#1682145	REDUCE cov: 2090 ft: 13222 corp: 3078/361Kb lim: 585 exec/s: 29002 rss: 43Mb L: 171/584 MS: 2 ChangeBit-EraseBytes-
#1682366	REDUCE cov: 2090 ft: 13222 corp: 3078/361Kb lim: 585 exec/s: 29006 rss: 43Mb L: 157/584 MS: 1 EraseBytes-
#1682463	REDUCE cov: 2090 ft: 13222 corp: 3078/361Kb lim: 585 exec/s: 29007 rss: 43Mb L: 120/584 MS: 2 ShuffleBytes-EraseBytes-
#1682591	REDUCE cov: 2090 ft: 13223 corp: 3079/362Kb lim: 585 exec/s: 29010 rss: 43Mb L: 474/584 MS: 3 InsertRepeatedBytes-EraseBytes-CopyPart-
#1683032	REDUCE cov: 2090 ft: 13223 corp: 3079/362Kb lim: 585 exec/s: 29017 rss: 43Mb L: 93/584 MS: 1 EraseBytes-
#1683126	REDUCE cov: 2090 ft: 13223 corp: 3079/362Kb lim: 585 exec/s: 29019 rss: 43Mb L: 427/584 MS: 4 InsertByte-ChangeBit-EraseBytes-CopyPart-

thread '<unnamed>' (5777) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5777== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 1 InsertRepeatedBytes-; base unit: ae8f090bdc0e08b5b5ae33464b415bbc9209f51a
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-dfdb48ad211fecbeca219d4afea3c018e65bf107

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-dfdb48ad211fecbeca219d4afea3c018e65bf107

Output of `std::fmt::Debug`:

	[103, 105, 102, 98, 101, 105, 115, 104, 10, 49, 46, 52, 46, 51, 46, 52, 32, 97, 22, 221, 154, 195, 179, 46, 120, 110, 45, 45, 100, 48, 84, 84, 84, 84, 84, 84, 84, 83, 83, 83, 53, 48, 55, 53, 58, 53, 50, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 123, 83, 83, 87, 83, 83, 0, 0, 0, 0, 0, 0, 83, 59, 83, 83, 83, 83, 83, 83, 38, 83, 83, 83, 83, 0, 0, 0, 0, 0, 46, 120, 110, 45, 45, 100, 48, 84, 84, 84, 84, 84, 84, 84, 83, 83, 83, 53, 48, 55, 53, 58, 53, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 123, 83, 83, 87, 83, 83, 0, 0, 0, 0, 0, 0, 83, 59, 83, 83, 83, 83, 83, 83, 38, 83, 83, 83, 83, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 83, 83, 45, 83, 89, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 84, 84, 84, 84, 84, 84, 84, 84, 84, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 83, 83, 45, 83, 89, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 108, 101, 44, 0, 0, 255, 46, 48, 0]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-dfdb48ad211fecbeca219d4afea3c018e65bf107

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-dfdb48ad211fecbeca219d4afea3c018e65bf107

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.0uouqkccLy corpus/dns_hosts_parse`
```
reasons:
```
14999-#1683032	REDUCE cov: 2090 ft: 13223 corp: 3079/362Kb lim: 585 exec/s: 29017 rss: 43Mb L: 93/584 MS: 1 EraseBytes-
15000-#1683126	REDUCE cov: 2090 ft: 13223 corp: 3079/362Kb lim: 585 exec/s: 29019 rss: 43Mb L: 427/584 MS: 4 InsertByte-ChangeBit-EraseBytes-CopyPart-
15001-
15002:thread '<unnamed>' (5777) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
15003-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
15004-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
15005-==5777== ERROR: libFuzzer: deadly signal
15006-NOTE: libFuzzer has rudimentary signal handlers.
15007-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
15008-SUMMARY: libFuzzer: deadly signal
15009-MS: 1 InsertRepeatedBytes-; base unit: ae8f090bdc0e08b5b5ae33464b415bbc9209f51a
15010-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-dfdb48ad211fecbeca219d4afea3c018e65bf107
15011-
15012-────────────────────────────────────────────────────────────────────────────────
15013-
15014-Failing input:
15015-
15016-	artifacts/dns_hosts_parse/crash-dfdb48ad211fecbeca219d4afea3c018e65bf107
15017-
15018-Output of `std::fmt::Debug`:
15019-
15020-	[103, 105, 102, 98, 101, 105, 115, 104, 10, 49, 46, 52, 46, 51, 46, 52, 32, 97, 22, 221, 154, 195, 179, 46, 120, 110, 45, 45, 100, 48, 84, 84, 84, 84, 84, 84, 84, 83, 83, 83, 53, 48, 55, 53, 58, 53, 50, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 123, 83, 83, 87, 83, 83, 0, 0, 0, 0, 0, 0, 83, 59, 83, 83, 83, 83, 83, 83, 38, 83, 83, 83, 83, 0, 0, 0, 0, 0, 46, 120, 110, 45, 45, 100, 48, 84, 84, 84, 84, 84, 84, 84, 83, 83, 83, 53, 48, 55, 53, 58, 53, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 123, 83, 83, 87, 83, 83, 0, 0, 0, 0, 0, 0, 83, 59, 83, 83, 83, 83, 83, 83, 38, 83, 83, 83, 83, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 83, 83, 45, 83, 89, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 84, 84, 84, 84, 84, 84, 84, 84, 84, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 83, 83, 45, 83, 89, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 83, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 84, 108, 101, 44, 0, 0, 255, 46, 48, 0]
15021-
15022-Reproduce with:
15023-
15024-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-dfdb48ad211fecbeca219d4afea3c018e65bf107
15025-
15026-Minimize test case with:
15027-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.UejtjCcNga corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#31954	REDUCE cov: 44 ft: 64 corp: 23/541b lim: 265 exec/s: 0 rss: 42Mb L: 17/122 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#32690	REDUCE cov: 44 ft: 64 corp: 23/540b lim: 265 exec/s: 0 rss: 42Mb L: 121/121 MS: 1 EraseBytes-
#40191	REDUCE cov: 44 ft: 64 corp: 23/538b lim: 337 exec/s: 0 rss: 42Mb L: 37/121 MS: 1 EraseBytes-
#41612	REDUCE cov: 44 ft: 64 corp: 23/533b lim: 345 exec/s: 0 rss: 42Mb L: 116/116 MS: 1 EraseBytes-
#43549	REDUCE cov: 44 ft: 64 corp: 23/531b lim: 361 exec/s: 0 rss: 42Mb L: 32/116 MS: 2 ChangeBit-EraseBytes-
#44225	REDUCE cov: 44 ft: 64 corp: 23/529b lim: 361 exec/s: 0 rss: 42Mb L: 114/114 MS: 1 EraseBytes-
#50821	REDUCE cov: 44 ft: 64 corp: 23/528b lim: 425 exec/s: 0 rss: 42Mb L: 61/114 MS: 1 EraseBytes-
#58376	REDUCE cov: 44 ft: 64 corp: 23/522b lim: 497 exec/s: 0 rss: 42Mb L: 32/114 MS: 5 CrossOver-CMP-ChangeBinInt-EraseBytes-PersAutoDict- DE: "\001\000"-"\001\000\000\000"-
#69313	REDUCE cov: 44 ft: 64 corp: 23/520b lim: 603 exec/s: 0 rss: 42Mb L: 30/114 MS: 2 CMP-EraseBytes- DE: "\377\377"-
#81250	REDUCE cov: 44 ft: 64 corp: 23/519b lim: 720 exec/s: 0 rss: 42Mb L: 60/114 MS: 2 EraseBytes-ChangeBinInt-
#114796	REDUCE cov: 44 ft: 64 corp: 23/518b lim: 1046 exec/s: 0 rss: 42Mb L: 36/114 MS: 1 EraseBytes-
#117064	REDUCE cov: 44 ft: 64 corp: 23/517b lim: 1066 exec/s: 0 rss: 42Mb L: 35/114 MS: 3 ChangeBit-InsertByte-EraseBytes-
#139360	REDUCE cov: 44 ft: 64 corp: 23/516b lim: 1286 exec/s: 0 rss: 42Mb L: 29/114 MS: 1 EraseBytes-
#140803	REDUCE cov: 44 ft: 64 corp: 23/515b lim: 1296 exec/s: 0 rss: 42Mb L: 16/114 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#158345	REDUCE cov: 44 ft: 64 corp: 23/512b lim: 1466 exec/s: 0 rss: 42Mb L: 30/114 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#160712	REDUCE cov: 44 ft: 64 corp: 23/506b lim: 1486 exec/s: 0 rss: 42Mb L: 29/114 MS: 2 InsertByte-EraseBytes-
#225625	REDUCE cov: 44 ft: 64 corp: 23/505b lim: 2122 exec/s: 0 rss: 42Mb L: 15/114 MS: 3 CMP-EraseBytes-CopyPart- DE: "\001\001\000\000\000\000\000\000"-
#241211	REDUCE cov: 44 ft: 64 corp: 23/504b lim: 2276 exec/s: 0 rss: 42Mb L: 31/114 MS: 1 EraseBytes-
#262145	REDUCE cov: 44 ft: 64 corp: 23/502b lim: 2474 exec/s: 0 rss: 42Mb L: 58/114 MS: 4 EraseBytes-CopyPart-PersAutoDict-CrossOver- DE: "\001\001\000\000\000\000\000\000"-
#273506	REDUCE cov: 44 ft: 64 corp: 23/498b lim: 2584 exec/s: 0 rss: 42Mb L: 54/114 MS: 1 EraseBytes-
#291188	REDUCE cov: 44 ft: 64 corp: 23/493b lim: 2760 exec/s: 0 rss: 42Mb L: 26/114 MS: 2 InsertByte-EraseBytes-
#316783	REDUCE cov: 44 ft: 64 corp: 23/483b lim: 3013 exec/s: 0 rss: 42Mb L: 23/114 MS: 5 InsertByte-InsertByte-EraseBytes-CopyPart-CrossOver-
#350647	REDUCE cov: 44 ft: 64 corp: 23/479b lim: 3343 exec/s: 0 rss: 42Mb L: 21/114 MS: 4 ChangeBit-ChangeBinInt-CrossOver-EraseBytes-
#355498	REDUCE cov: 44 ft: 64 corp: 23/477b lim: 3387 exec/s: 0 rss: 42Mb L: 19/114 MS: 1 EraseBytes-
#363094	REDUCE cov: 44 ft: 64 corp: 23/476b lim: 3453 exec/s: 0 rss: 42Mb L: 18/114 MS: 1 EraseBytes-
#383120	REDUCE cov: 44 ft: 64 corp: 23/475b lim: 3651 exec/s: 0 rss: 42Mb L: 17/114 MS: 1 EraseBytes-
#426674	REDUCE cov: 44 ft: 64 corp: 23/474b lim: 4080 exec/s: 0 rss: 42Mb L: 25/114 MS: 4 EraseBytes-ChangeBit-ChangeBit-CrossOver-
#434303	REDUCE cov: 44 ft: 64 corp: 23/473b lim: 4096 exec/s: 0 rss: 42Mb L: 28/114 MS: 4 ShuffleBytes-ShuffleBytes-CopyPart-EraseBytes-
#438775	REDUCE cov: 44 ft: 64 corp: 23/472b lim: 4096 exec/s: 0 rss: 42Mb L: 24/114 MS: 2 EraseBytes-ChangeBinInt-
#444777	REDUCE cov: 44 ft: 64 corp: 23/471b lim: 4096 exec/s: 0 rss: 42Mb L: 27/114 MS: 2 EraseBytes-InsertByte-
#453259	REDUCE cov: 44 ft: 64 corp: 23/470b lim: 4096 exec/s: 0 rss: 42Mb L: 113/113 MS: 2 EraseBytes-CopyPart-
#458911	REDUCE cov: 44 ft: 64 corp: 23/468b lim: 4096 exec/s: 0 rss: 42Mb L: 22/113 MS: 2 EraseBytes-CrossOver-
#462073	REDUCE cov: 44 ft: 64 corp: 23/467b lim: 4096 exec/s: 0 rss: 42Mb L: 112/112 MS: 2 ChangeByte-EraseBytes-
#485550	REDUCE cov: 44 ft: 64 corp: 23/466b lim: 4096 exec/s: 0 rss: 42Mb L: 53/112 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#500246	REDUCE cov: 44 ft: 64 corp: 23/465b lim: 4096 exec/s: 0 rss: 42Mb L: 21/112 MS: 1 EraseBytes-
#572759	REDUCE cov: 44 ft: 64 corp: 23/464b lim: 4096 exec/s: 0 rss: 42Mb L: 111/111 MS: 3 CopyPart-InsertByte-EraseBytes-
#623226	REDUCE cov: 44 ft: 64 corp: 23/463b lim: 4096 exec/s: 0 rss: 42Mb L: 110/110 MS: 2 EraseBytes-InsertByte-
#686039	REDUCE cov: 44 ft: 64 corp: 23/461b lim: 4096 exec/s: 0 rss: 42Mb L: 51/110 MS: 3 ChangeByte-EraseBytes-CopyPart-
#693482	REDUCE cov: 44 ft: 64 corp: 23/460b lim: 4096 exec/s: 0 rss: 42Mb L: 50/110 MS: 3 ShuffleBytes-PersAutoDict-EraseBytes- DE: "\377\377"-
#726843	REDUCE cov: 44 ft: 64 corp: 23/459b lim: 4096 exec/s: 0 rss: 42Mb L: 49/110 MS: 1 EraseBytes-
#772816	REDUCE cov: 44 ft: 64 corp: 23/457b lim: 4096 exec/s: 0 rss: 42Mb L: 28/110 MS: 3 EraseBytes-InsertByte-InsertByte-
#775706	REDUCE cov: 44 ft: 64 corp: 23/455b lim: 4096 exec/s: 0 rss: 42Mb L: 108/108 MS: 5 ShuffleBytes-EraseBytes-CrossOver-InsertRepeatedBytes-EraseBytes-
#781891	REDUCE cov: 44 ft: 64 corp: 23/454b lim: 4096 exec/s: 0 rss: 42Mb L: 107/107 MS: 5 ChangeByte-ChangeBinInt-InsertByte-ChangeBinInt-EraseBytes-
#782089	REDUCE cov: 44 ft: 64 corp: 23/450b lim: 4096 exec/s: 0 rss: 42Mb L: 24/107 MS: 3 CMP-CrossOver-EraseBytes- DE: "\377\377\377\377"-
#784376	REDUCE cov: 44 ft: 64 corp: 23/448b lim: 4096 exec/s: 0 rss: 42Mb L: 22/107 MS: 2 EraseBytes-EraseBytes-
#789868	REDUCE cov: 44 ft: 64 corp: 23/446b lim: 4096 exec/s: 0 rss: 42Mb L: 20/107 MS: 2 CopyPart-EraseBytes-
#986348	REDUCE cov: 44 ft: 64 corp: 23/445b lim: 4096 exec/s: 0 rss: 42Mb L: 48/107 MS: 5 ChangeBit-CopyPart-ChangeByte-ShuffleBytes-EraseBytes-
#1580006	REDUCE cov: 44 ft: 64 corp: 23/444b lim: 4096 exec/s: 0 rss: 42Mb L: 47/107 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#1660797	REDUCE cov: 44 ft: 64 corp: 23/443b lim: 4096 exec/s: 0 rss: 42Mb L: 106/106 MS: 1 EraseBytes-
#1719994	REDUCE cov: 44 ft: 64 corp: 23/442b lim: 4096 exec/s: 0 rss: 42Mb L: 105/105 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#1878202	REDUCE cov: 44 ft: 64 corp: 23/441b lim: 4096 exec/s: 1878202 rss: 42Mb L: 46/105 MS: 3 EraseBytes-ChangeBit-CopyPart-
#2272170	REDUCE cov: 44 ft: 64 corp: 23/440b lim: 4096 exec/s: 2272170 rss: 42Mb L: 45/105 MS: 3 CopyPart-ChangeByte-EraseBytes-
#3301827	REDUCE cov: 44 ft: 64 corp: 23/439b lim: 4096 exec/s: 3301827 rss: 42Mb L: 104/104 MS: 2 CrossOver-EraseBytes-
#3321749	REDUCE cov: 44 ft: 64 corp: 23/434b lim: 4096 exec/s: 3321749 rss: 42Mb L: 99/99 MS: 2 CopyPart-EraseBytes-
#3565561	REDUCE cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 1782780 rss: 42Mb L: 98/98 MS: 2 CrossOver-EraseBytes-
#3697656	REDUCE cov: 44 ft: 64 corp: 23/430b lim: 4096 exec/s: 1848828 rss: 42Mb L: 95/95 MS: 5 ChangeBinInt-CopyPart-ShuffleBytes-CopyPart-EraseBytes-
#3772951	REDUCE cov: 44 ft: 64 corp: 23/422b lim: 4096 exec/s: 1886475 rss: 42Mb L: 87/87 MS: 5 InsertRepeatedBytes-CopyPart-ChangeBinInt-EraseBytes-CopyPart-
#3790194	REDUCE cov: 44 ft: 64 corp: 23/421b lim: 4096 exec/s: 1895097 rss: 42Mb L: 86/86 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#3865425	REDUCE cov: 44 ft: 64 corp: 23/420b lim: 4096 exec/s: 1932712 rss: 42Mb L: 85/85 MS: 1 EraseBytes-
#4194304	pulse  cov: 44 ft: 64 corp: 23/420b lim: 4096 exec/s: 2097152 rss: 42Mb
#4213377	REDUCE cov: 44 ft: 64 corp: 23/419b lim: 4096 exec/s: 2106688 rss: 42Mb L: 84/84 MS: 2 EraseBytes-CopyPart-
#4488418	REDUCE cov: 44 ft: 64 corp: 23/418b lim: 4096 exec/s: 2244209 rss: 42Mb L: 83/83 MS: 1 EraseBytes-
#5052812	REDUCE cov: 44 ft: 64 corp: 23/416b lim: 4096 exec/s: 2526406 rss: 42Mb L: 81/81 MS: 4 EraseBytes-ChangeBinInt-CrossOver-CopyPart-
#5312539	REDUCE cov: 44 ft: 64 corp: 23/415b lim: 4096 exec/s: 2656269 rss: 42Mb L: 80/80 MS: 2 ShuffleBytes-EraseBytes-
#5471529	REDUCE cov: 44 ft: 64 corp: 23/413b lim: 4096 exec/s: 1823843 rss: 42Mb L: 78/78 MS: 5 CrossOver-ShuffleBytes-ShuffleBytes-ShuffleBytes-EraseBytes-
#5480436	REDUCE cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 1826812 rss: 42Mb L: 77/77 MS: 2 InsertByte-EraseBytes-
#8388608	pulse  cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 2097152 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 1864135 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 1864135 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 1813753 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 1789569 rss: 42Mb
#214509931	DONE   cov: 44 ft: 64 corp: 23/412b lim: 4096 exec/s: 1772809 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000" # Uses: 3991551
"\001\000" # Uses: 4044756
"\377\377" # Uses: 4044325
"\001\001\000\000\000\000\000\000" # Uses: 3863020
"\377\377\377\377" # Uses: 3965251
###### End of recommended dictionary. ######
Done 214509931 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.UejtjCcNga corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.g8RY3euSS1 corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#23679689	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 260216 rss: 43Mb L: 117/2971 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#23833041	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 261901 rss: 43Mb L: 2910/2971 MS: 2 ChangeBinInt-EraseBytes-
#23849690	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 259235 rss: 43Mb L: 105/2971 MS: 4 EraseBytes-InsertByte-ShuffleBytes-ChangeBinInt-
#24280059	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 261075 rss: 43Mb L: 254/2971 MS: 4 EraseBytes-ShuffleBytes-ChangeBit-ChangeByte-
#24344501	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 261768 rss: 43Mb L: 2923/2971 MS: 2 ShuffleBytes-EraseBytes-
#24491198	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 260544 rss: 43Mb L: 128/2971 MS: 2 EraseBytes-ChangeBinInt-
#24946321	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 259857 rss: 43Mb L: 2890/2923 MS: 3 ChangeBinInt-ShuffleBytes-EraseBytes-
#25721007	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 259808 rss: 43Mb L: 2915/2915 MS: 1 EraseBytes-
#26302545	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 260421 rss: 43Mb L: 2886/2915 MS: 3 ShuffleBytes-EraseBytes-InsertRepeatedBytes-
#27036926	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 259970 rss: 43Mb L: 2884/2915 MS: 1 EraseBytes-
#27081000	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 260394 rss: 43Mb L: 39/2915 MS: 4 ChangeBinInt-EraseBytes-ChangeBinInt-CopyPart-
#27992397	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 259188 rss: 43Mb L: 98/2915 MS: 2 EraseBytes-ChangeByte-
#28160355	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 258351 rss: 43Mb L: 2913/2913 MS: 3 CMP-ChangeByte-EraseBytes- DE: "\036\000\000\000\000\000\000\000"-
#28236336	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 259048 rss: 43Mb L: 1427/2913 MS: 1 EraseBytes-
#28302613	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 259657 rss: 43Mb L: 2867/2910 MS: 2 EraseBytes-InsertRepeatedBytes-
#29192955	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 258344 rss: 43Mb L: 38/2910 MS: 2 ChangeBinInt-EraseBytes-
#30001176	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 258630 rss: 43Mb L: 2883/2910 MS: 1 EraseBytes-
#30423948	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 260033 rss: 43Mb L: 2830/2910 MS: 2 CopyPart-EraseBytes-
#30779164	REDUCE cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 258648 rss: 43Mb L: 178/2910 MS: 1 EraseBytes-
#31197394	DONE   cov: 247 ft: 696 corp: 131/23Kb lim: 4096 exec/s: 257829 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000" # Uses: 56738
"\000\000" # Uses: 56439
"\035\000\000\000\000\000\000\000" # Uses: 56822
"\366\377\377\377" # Uses: 56570
"\377\377\377\377\377\377\377\012" # Uses: 56342
"\000\000\000\000" # Uses: 56154
"\372\377\377\377" # Uses: 56569
"\004\000\000\000" # Uses: 56711
"\377\377\377\370" # Uses: 56271
"\037\000\000\000\000\000\000\000" # Uses: 56420
"\033\000\000\000\000\000\000\000" # Uses: 56209
"\000\000\000\002" # Uses: 56431
"\000\000\000V" # Uses: 56107
"\003www\006google\003com\000\001\001\000\000" # Uses: 55111
"\227\377\377\377" # Uses: 56244
"\377J" # Uses: 56210
"\371\377\377\377" # Uses: 55563
"\001\000\000\000\000\000\000#" # Uses: 55997
"\377\377\377\377\377\377\377\023" # Uses: 55717
"\000\000\000\000\000\000\000^" # Uses: 55320
"\0019" # Uses: 55865
"\006\000" # Uses: 55797
"\004name\004test\000\000\034\000\001" # Uses: 55377
"\003www\006google\222com\000\000\001\000\001" # Uses: 55188
"\002\000" # Uses: 55874
"\000\000\000\000\000\000\000\302" # Uses: 55460
"\376\377\377\217" # Uses: 55208
"\004name\001\000\010\000\004t\004na\203\000\001\000\000\000\000\000\001" # Uses: 54343
"\374\210ww\006google\003l\300\020\001\000\000\000\000" # Uses: 53581
"\003com\000\000\001\000\001" # Uses: 54334
"\001\000" # Uses: 54378
"\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\010\010\010\010\010\010\010\010\010\010\010gle\003com\000\000\001\000\001" # Uses: 51949
"\000\000\000\000\000\000\000\000" # Uses: 54087
"\000\011\000\000\000\000\000\000" # Uses: 53791
"\000\000\000\000\000\000oogle\003com\000\000\001\000\001\000v\000" # Uses: 52662
"\001\000\000\000\000\000|\246" # Uses: 52245
"\377\377\377\374" # Uses: 52885
"\377\377\377\377\377\377\377\354" # Uses: 52709
"\377\377" # Uses: 51421
"\177\002\000\000\000\000\000\000" # Uses: 51575
"\026!\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\006\001\001\001\001\001\001\001\001m\000\000\001\000\001" # Uses: 49359
"\354\377\377\377" # Uses: 49882
"\000\000\000\000\000\000\000\001" # Uses: 48922
"\003www\006g\370\003www\006goog\000v\000\000\001\000\001" # Uses: 48022
"\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\010\010\010\010\010\010\010gle\003com\000\000\001\000\001" # Uses: 47303
"\001\000\000\343" # Uses: 48477
"\000\372" # Uses: 48095
"\001\000\000\000\000\000\000\004" # Uses: 47967
"\003www\006google\003co}\000\000\001\000\001" # Uses: 47790
"\026!\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\026\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\000\000\001\000\001" # Uses: 44934
"\026!\026\026\026\026\026\026\026\026\026\026\026\026\026\234\026\026\026\026\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\000\000\001\000\001" # Uses: 39215
")\000\000\000\000\000\000\000" # Uses: 40752
"\010\010\010\010\010\010\010\010\010\002\002\002\002\002\002\002\002\002\002\002\002\010\010\010\010\010\010\010\010\010\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001+\001\011\001e\003com\000\000\001\000\001" # Uses: 28782
"\377\377\377\377\377\377\377\010" # Uses: 30256
"\003www\006goo\000T\000\000\201\200\000\001" # Uses: 21997
"\315\377\377\377" # Uses: 15787
"\036\000\000\000\000\000\000\000" # Uses: 4880
###### End of recommended dictionary. ######
Done 31197394 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.g8RY3euSS1 corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.ErylMcMkxo corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#3273367	REDUCE cov: 101 ft: 269 corp: 62/1868b lim: 4096 exec/s: 1636683 rss: 43Mb L: 117/132 MS: 1 EraseBytes-
#3659883	REDUCE cov: 101 ft: 287 corp: 63/1982b lim: 4096 exec/s: 1219961 rss: 43Mb L: 114/132 MS: 1 ChangeByte-
#3783219	REDUCE cov: 101 ft: 287 corp: 63/1980b lim: 4096 exec/s: 1261073 rss: 43Mb L: 114/132 MS: 1 EraseBytes-
#4194304	pulse  cov: 101 ft: 287 corp: 63/1980b lim: 4096 exec/s: 1398101 rss: 43Mb
#4400610	REDUCE cov: 101 ft: 287 corp: 63/1977b lim: 4096 exec/s: 1100152 rss: 43Mb L: 114/132 MS: 1 EraseBytes-
#4474227	REDUCE cov: 101 ft: 287 corp: 63/1961b lim: 4096 exec/s: 1118556 rss: 43Mb L: 34/132 MS: 2 ChangeBit-EraseBytes-
#4497010	REDUCE cov: 101 ft: 287 corp: 63/1960b lim: 4096 exec/s: 1124252 rss: 43Mb L: 114/132 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#5249620	REDUCE cov: 101 ft: 287 corp: 63/1958b lim: 4096 exec/s: 1312405 rss: 43Mb L: 46/132 MS: 5 ChangeByte-ChangeBit-CrossOver-ShuffleBytes-EraseBytes-
#6419884	REDUCE cov: 101 ft: 287 corp: 63/1957b lim: 4096 exec/s: 1283976 rss: 43Mb L: 20/132 MS: 4 EraseBytes-ChangeBinInt-ChangeBit-CrossOver-
#8388608	pulse  cov: 101 ft: 287 corp: 63/1957b lim: 4096 exec/s: 1198372 rss: 43Mb
#9054123	REDUCE cov: 101 ft: 287 corp: 63/1947b lim: 4096 exec/s: 1131765 rss: 43Mb L: 24/132 MS: 4 CMP-ChangeBinInt-EraseBytes-CopyPart- DE: "\000\014"-
#10699625	REDUCE cov: 101 ft: 287 corp: 63/1946b lim: 4096 exec/s: 1069962 rss: 43Mb L: 114/132 MS: 2 ChangeByte-EraseBytes-
#11176816	REDUCE cov: 101 ft: 288 corp: 64/2060b lim: 4096 exec/s: 1117681 rss: 43Mb L: 114/132 MS: 1 CopyPart-
#12616104	REDUCE cov: 101 ft: 288 corp: 64/2052b lim: 4096 exec/s: 1146918 rss: 43Mb L: 14/132 MS: 3 InsertByte-EraseBytes-ChangeBinInt-
#13157851	NEW    cov: 101 ft: 292 corp: 65/2166b lim: 4096 exec/s: 1096487 rss: 43Mb L: 114/132 MS: 2 ShuffleBytes-CopyPart-
#14776830	REDUCE cov: 101 ft: 292 corp: 65/2164b lim: 4096 exec/s: 1136679 rss: 43Mb L: 44/132 MS: 4 EraseBytes-ChangeByte-ChangeBit-CrossOver-
#14832443	REDUCE cov: 101 ft: 292 corp: 65/2161b lim: 4096 exec/s: 1140957 rss: 43Mb L: 41/132 MS: 3 CrossOver-CopyPart-EraseBytes-
#14847345	REDUCE cov: 101 ft: 292 corp: 65/2158b lim: 4096 exec/s: 1142103 rss: 43Mb L: 38/132 MS: 2 ChangeBit-EraseBytes-
#16250192	REDUCE cov: 101 ft: 292 corp: 65/2156b lim: 4096 exec/s: 1083346 rss: 43Mb L: 36/132 MS: 2 ChangeBit-EraseBytes-
#16252683	REDUCE cov: 101 ft: 292 corp: 65/2155b lim: 4096 exec/s: 1083512 rss: 43Mb L: 35/132 MS: 1 EraseBytes-
#16256230	REDUCE cov: 101 ft: 292 corp: 65/2154b lim: 4096 exec/s: 1083748 rss: 43Mb L: 34/132 MS: 2 ChangeBinInt-EraseBytes-
#16777216	pulse  cov: 101 ft: 292 corp: 65/2154b lim: 4096 exec/s: 1118481 rss: 43Mb
#17887751	NEW    cov: 101 ft: 294 corp: 66/2268b lim: 4096 exec/s: 1117984 rss: 43Mb L: 114/132 MS: 1 ChangeBinInt-
#18761755	REDUCE cov: 101 ft: 294 corp: 66/2263b lim: 4096 exec/s: 1103632 rss: 43Mb L: 45/132 MS: 4 CrossOver-ShuffleBytes-EraseBytes-ChangeByte-
#22712905	REDUCE cov: 101 ft: 294 corp: 66/2255b lim: 4096 exec/s: 1081566 rss: 43Mb L: 37/132 MS: 5 ShuffleBytes-CMP-ChangeBit-EraseBytes-ChangeBit- DE: "\000\000\000\006"-
#23639946	NEW    cov: 101 ft: 297 corp: 67/2369b lim: 4096 exec/s: 1074543 rss: 43Mb L: 114/132 MS: 1 CopyPart-
#23644233	NEW    cov: 101 ft: 298 corp: 68/2531b lim: 4096 exec/s: 1074737 rss: 43Mb L: 162/162 MS: 2 ChangeByte-CopyPart-
#23662804	NEW    cov: 101 ft: 301 corp: 69/2672b lim: 4096 exec/s: 1075582 rss: 43Mb L: 141/162 MS: 1 EraseBytes-
#23678607	REDUCE cov: 101 ft: 301 corp: 69/2662b lim: 4096 exec/s: 1076300 rss: 43Mb L: 152/152 MS: 3 InsertByte-CopyPart-EraseBytes-
#23821184	REDUCE cov: 101 ft: 301 corp: 69/2650b lim: 4096 exec/s: 1082781 rss: 43Mb L: 140/141 MS: 2 ChangeByte-EraseBytes-
#23827480	REDUCE cov: 101 ft: 301 corp: 69/2641b lim: 4096 exec/s: 1083067 rss: 43Mb L: 131/141 MS: 1 EraseBytes-
#23865146	REDUCE cov: 101 ft: 301 corp: 69/2633b lim: 4096 exec/s: 1084779 rss: 43Mb L: 133/133 MS: 1 EraseBytes-
#24048023	REDUCE cov: 101 ft: 301 corp: 69/2616b lim: 4096 exec/s: 1093091 rss: 43Mb L: 116/132 MS: 2 ShuffleBytes-EraseBytes-
#25535080	REDUCE cov: 101 ft: 301 corp: 69/2606b lim: 4096 exec/s: 1063961 rss: 43Mb L: 121/132 MS: 2 ChangeByte-EraseBytes-
#25856062	REDUCE cov: 101 ft: 302 corp: 70/2722b lim: 4096 exec/s: 1077335 rss: 43Mb L: 116/132 MS: 2 ShuffleBytes-CopyPart-
#28221685	REDUCE cov: 101 ft: 302 corp: 70/2714b lim: 4096 exec/s: 1045247 rss: 43Mb L: 6/132 MS: 3 EraseBytes-EraseBytes-ChangeBit-
#29514398	REDUCE cov: 101 ft: 302 corp: 70/2712b lim: 4096 exec/s: 1054085 rss: 43Mb L: 114/132 MS: 3 InsertRepeatedBytes-EraseBytes-EraseBytes-
#29636214	REDUCE cov: 101 ft: 307 corp: 71/2826b lim: 4096 exec/s: 1058436 rss: 43Mb L: 114/132 MS: 1 ChangeBinInt-
#30239215	REDUCE cov: 101 ft: 311 corp: 72/2940b lim: 4096 exec/s: 1079971 rss: 43Mb L: 114/132 MS: 1 ChangeByte-
#30393567	REDUCE cov: 101 ft: 311 corp: 72/2933b lim: 4096 exec/s: 1048054 rss: 43Mb L: 114/132 MS: 2 CrossOver-EraseBytes-
#32310979	REDUCE cov: 101 ft: 311 corp: 72/2931b lim: 4096 exec/s: 1077032 rss: 43Mb L: 114/132 MS: 2 ChangeBit-EraseBytes-
#33554432	pulse  cov: 101 ft: 311 corp: 72/2931b lim: 4096 exec/s: 1048576 rss: 43Mb
#36801627	REDUCE cov: 101 ft: 311 corp: 72/2928b lim: 4096 exec/s: 1051475 rss: 43Mb L: 12/132 MS: 3 ChangeBinInt-EraseBytes-ShuffleBytes-
#38959925	REDUCE cov: 101 ft: 311 corp: 72/2923b lim: 4096 exec/s: 1052970 rss: 43Mb L: 45/132 MS: 3 ChangeASCIIInt-ChangeByte-EraseBytes-
#38964046	REDUCE cov: 101 ft: 311 corp: 72/2921b lim: 4096 exec/s: 1053082 rss: 43Mb L: 43/132 MS: 1 EraseBytes-
#45725544	REDUCE cov: 101 ft: 311 corp: 72/2918b lim: 4096 exec/s: 1039216 rss: 43Mb L: 31/132 MS: 3 EraseBytes-CrossOver-ChangeBinInt-
#45728811	REDUCE cov: 101 ft: 311 corp: 72/2917b lim: 4096 exec/s: 1039291 rss: 43Mb L: 30/132 MS: 2 ChangeByte-EraseBytes-
#45737867	REDUCE cov: 101 ft: 311 corp: 72/2915b lim: 4096 exec/s: 1039496 rss: 43Mb L: 28/132 MS: 1 EraseBytes-
#46321451	REDUCE cov: 101 ft: 311 corp: 72/2912b lim: 4096 exec/s: 1052760 rss: 43Mb L: 5/132 MS: 4 EraseBytes-ChangeBinInt-PersAutoDict-EraseBytes- DE: "\001\000\000,"-
#50355069	REDUCE cov: 101 ft: 311 corp: 72/2911b lim: 4096 exec/s: 1049063 rss: 43Mb L: 27/132 MS: 3 ChangeBit-EraseBytes-ChangeBit-
#50425130	REDUCE cov: 101 ft: 311 corp: 72/2910b lim: 4096 exec/s: 1050523 rss: 43Mb L: 26/132 MS: 1 EraseBytes-
#55157317	REDUCE cov: 101 ft: 311 corp: 72/2909b lim: 4096 exec/s: 1040704 rss: 43Mb L: 4/132 MS: 2 EraseBytes-ChangeBit-
#62705751	REDUCE cov: 101 ft: 311 corp: 72/2903b lim: 4096 exec/s: 1045095 rss: 43Mb L: 108/132 MS: 4 ChangeByte-PersAutoDict-ShuffleBytes-EraseBytes- DE: "\015\000\000\000\000\000\000\000"-
#63277887	REDUCE cov: 101 ft: 311 corp: 72/2899b lim: 4096 exec/s: 1037342 rss: 43Mb L: 104/132 MS: 1 EraseBytes-
#63935278	REDUCE cov: 101 ft: 311 corp: 72/2889b lim: 4096 exec/s: 1048119 rss: 43Mb L: 94/132 MS: 1 EraseBytes-
#63998975	REDUCE cov: 101 ft: 311 corp: 72/2888b lim: 4096 exec/s: 1049163 rss: 43Mb L: 93/132 MS: 2 CMP-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#67108864	pulse  cov: 101 ft: 311 corp: 72/2888b lim: 4096 exec/s: 1048576 rss: 43Mb
#85209348	REDUCE cov: 101 ft: 311 corp: 72/2885b lim: 4096 exec/s: 1039138 rss: 43Mb L: 23/132 MS: 3 ChangeBit-EraseBytes-CrossOver-
#85212029	REDUCE cov: 101 ft: 311 corp: 72/2884b lim: 4096 exec/s: 1039171 rss: 43Mb L: 22/132 MS: 1 EraseBytes-
#110900911	REDUCE cov: 101 ft: 311 corp: 72/2882b lim: 4096 exec/s: 1036457 rss: 43Mb L: 20/132 MS: 2 ChangeBinInt-EraseBytes-
#110950793	REDUCE cov: 101 ft: 311 corp: 72/2881b lim: 4096 exec/s: 1036923 rss: 43Mb L: 19/132 MS: 2 CopyPart-EraseBytes-
#114163138	REDUCE cov: 101 ft: 311 corp: 72/2876b lim: 4096 exec/s: 1037846 rss: 43Mb L: 14/132 MS: 5 PersAutoDict-ChangeBinInt-ChangeByte-InsertByte-EraseBytes- DE: "\000\014"-
#114346804	REDUCE cov: 101 ft: 311 corp: 72/2875b lim: 4096 exec/s: 1039516 rss: 43Mb L: 13/132 MS: 1 EraseBytes-
#124865384	DONE   cov: 101 ft: 311 corp: 72/2875b lim: 4096 exec/s: 1031945 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\000" # Uses: 923271
"\000\000" # Uses: 944598
"\001\000\000\000" # Uses: 940262
"\000\000\000\000\000\000\000\024" # Uses: 924900
"\024\000\000\200" # Uses: 940888
" \000\000\020" # Uses: 939765
"\015\000\000\000\000\000\000\000" # Uses: 923006
"\001\000" # Uses: 943498
"\377\005" # Uses: 943617
"\001\000\000," # Uses: 930487
"\000\014" # Uses: 861761
"\000\000\000\006" # Uses: 742653
"\377\377\377\377\377\377\377\377" # Uses: 419769
###### End of recommended dictionary. ######
Done 124865384 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.ErylMcMkxo corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.aPupYFZRFs corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\\" # Uses: 1005
"\001\010" # Uses: 975
"\001\000\000\000\000\000\000\004" # Uses: 970
"2\003\000\000\000\000\000\000" # Uses: 938
"\377\377\352\000" # Uses: 980
"\377\377\377\377\377\377\377\036" # Uses: 956
"\376\377\377\377\377\377\377\377" # Uses: 955
"\375\000\000\000" # Uses: 938
"\000\000\000\000\000\000\001\224" # Uses: 901
"\000\000\375\004" # Uses: 893
"6\000\000\000\000\000\000\000" # Uses: 875
"^\000\000\000\000\000\000\000" # Uses: 878
":\003\000\000\000\000\000\000" # Uses: 872
"\000\000\261\000" # Uses: 918
"\377\023" # Uses: 862
"\372\000\000\000\000\000\000\000" # Uses: 791
"\000\000\000\000\000\000\000%" # Uses: 743
";\000\000\000\000\000\000\000" # Uses: 800
"\377\377\377\025" # Uses: 816
"2\001\000\000\000\000\000\000" # Uses: 788
"\275\000" # Uses: 746
"\000\005" # Uses: 761
"\000\251" # Uses: 735
"\001\366\377\377" # Uses: 686
"\001\000\000\000\000\000\000\031" # Uses: 726
"\377\377\177\370" # Uses: 704
"@\000\000\000\000\000\000\000" # Uses: 686
"'\376\375\377" # Uses: 671
"\357\377\377\377" # Uses: 616
"\000\001\000\000" # Uses: 635
"\000\377\000\000" # Uses: 633
"\376\377\377\360" # Uses: 631
"\001<" # Uses: 654
"\206\000" # Uses: 663
"[\000\000\000" # Uses: 586
"\023\000" # Uses: 589
"\000\000\000\000\000\000\000\006" # Uses: 560
"[\000" # Uses: 504
"Z\000" # Uses: 447
"\001\000\000\000\000\000\005l" # Uses: 448
"\327\000\000\000\000\000\000\000" # Uses: 444
":\000\000\000\000\000\000\000" # Uses: 428
"\001\000\000\000\000\000\016\014" # Uses: 407
"\377\377\277\377" # Uses: 436
"\000\000\000\231" # Uses: 422
"\377\377\377\377\377\377\013\000" # Uses: 416
"\001\000\000\034" # Uses: 371
"\377/\000\000\000\000\000\000" # Uses: 406
"\004\000\000\000\000\000\000\000" # Uses: 395
"\034\000" # Uses: 358
"\377\000\000\000" # Uses: 333
"\\\000\000\000" # Uses: 345
"}\201\203\377" # Uses: 302
"\320\002\000\000" # Uses: 292
"\000\000\000\000\000\000\000\005" # Uses: 290
"?\000\000\000" # Uses: 304
"\000\000\000\000\000\000\000\007" # Uses: 294
"\006\000\000\000\000\000\000\000" # Uses: 255
"\005\000\000\000" # Uses: 264
"@\000" # Uses: 218
"\377\377\377\377\377\377\377)" # Uses: 227
"\000\000\000\000\000\000\000\004" # Uses: 251
"-\000\000\000" # Uses: 243
"\010\000\000\000" # Uses: 241
"\265\000" # Uses: 227
"\377\377\377\377\377\377\000J" # Uses: 184
"\001\000\000\000\000\000\000\300" # Uses: 163
"h\000\000\000\000\000\000\000" # Uses: 167
"\001\000\000\275" # Uses: 167
"\377\377\377\377\377\377\377\002" # Uses: 128
"\367\003\000\000\000\000\000\000" # Uses: 126
"\017\377\377\377\377\377\377\377" # Uses: 146
"\001\000\000\000\000\000\000 " # Uses: 117
"UUUUUUU\005" # Uses: 113
"\001\004" # Uses: 96
"\262\000\000\000\000\000\000\000" # Uses: 56
"\021\000" # Uses: 63
"r\000" # Uses: 53
###### End of recommended dictionary. ######
Done 1990052 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.aPupYFZRFs corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.oMEIDa0Ev3 corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\011S\011\011\011\011\011\000\011" # Uses: 315
"X\000\000\000" # Uses: 338
"\377\377\377Q" # Uses: 282
"\177\377\377\377\377\377\377\370" # Uses: 294
"\010\011\011\011\011\011\377\377\377" # Uses: 303
"%\013\354\013\013\262\013\013\013\013\013" # Uses: 311
"\011\011\000\000\000\000\000\011\011" # Uses: 305
"\001\014" # Uses: 278
"\011\011\363\011\011\011\011\011\011" # Uses: 257
"\362\000\000\000" # Uses: 270
"\027\242\020\000\000\000\000\000" # Uses: 224
"\001\001\000\000" # Uses: 266
"\011\011~\000\000\000\000\000\000" # Uses: 283
"\363\011\011\011\011\011\011\011\011" # Uses: 257
"\000\002" # Uses: 274
"\324P\377\377" # Uses: 261
"\011\011\0116I\011\011\011\011" # Uses: 255
"\027\001\000\000\000\000\000\000" # Uses: 261
"\377\377\377\377\377\377\377\036" # Uses: 265
"\011\011\011\011\011\011\000\000\000" # Uses: 226
"\003\000\000\000" # Uses: 254
"~\377\377\377\377\377\377\361" # Uses: 258
"\377\377\377\377\377\377\377\024" # Uses: 244
" \003\000\000\000\000\000\000" # Uses: 258
"\014\000\000\000\000\000\000\000" # Uses: 260
"r\001\000\000\000\000\000\000" # Uses: 232
"\037\000\000\000\000\000\000\000" # Uses: 238
"\011\011\011\011\012\000\000\000\000" # Uses: 225
"\177\000\000\000" # Uses: 234
"\377=" # Uses: 224
"\027\000\000\000\000\000\000\000" # Uses: 214
"\011\011\011\010\000\377\004\001\003" # Uses: 207
"\000\000\000\000\000\000\000\010" # Uses: 208
"\377\001" # Uses: 223
"\001\000\000\000\000\000\000\030" # Uses: 217
"\005\312\377\377\377" # Uses: 195
"    \330      \000\000\000\000\000" # Uses: 182
"\017\000\000\000\000\000\000\000" # Uses: 190
"\011\011\011\011\011\031\011\011\011" # Uses: 190
"\001\361" # Uses: 161
"q\232\207\\\262)\000\000" # Uses: 190
"\017\000\000\000" # Uses: 167
"\011\000\000\006\006\006\006\011\011" # Uses: 172
"\010\000\000\000\000\000\000\000" # Uses: 193
"\013\000\000\000\000\000\000\000" # Uses: 162
"\011\011\011z\012\000\000\006\000" # Uses: 173
"\000\000\000\000\000\000\000\001" # Uses: 165
"\255\202\031\000\000\000\000\000" # Uses: 144
"\011\012\000\000\000\000\000\000\011" # Uses: 149
"\000\200" # Uses: 147
"\001\000" # Uses: 158
"\000\012" # Uses: 145
"\000\000\000\000\000\000\000\003" # Uses: 157
"+           \000\000\000\000" # Uses: 145
"\000\000\001\000\000\030\001\000        " # Uses: 143
"    \330           " # Uses: 149
"\000\000\000\000\000\000\001\200" # Uses: 125
"!\000\000\000\000\000\000\000" # Uses: 125
"         \000\000\000\000\000\000\000" # Uses: 118
"\001\000\000\352" # Uses: 105
"FQT\376" # Uses: 105
"\001\000\000\000\000\000\000\006" # Uses: 96
"          \330     " # Uses: 125
"\000\000\000\000\000\000\000\024" # Uses: 105
"\006\000\000\000\000\000" # Uses: 71
"\377\006" # Uses: 64
"\001\000\000\000\000\000\006\000" # Uses: 60
"tps\002\001/\011\037mozilla/3.0 (x04; linux x86_64)\010\027gzip, defetexample.com\003" # Uses: 67
"~\000\000\000\000\000\000\000\011" # Uses: 69
"\001\000\000\004" # Uses: 63
"\377\377\377\377\377\377\377\011" # Uses: 55
"0\011\001\011\015\011\011\011\011" # Uses: 26
"\377\377\377\377\377\377\013\000" # Uses: 29
"\001\000\000\000\000\000\000p" # Uses: 25
"\377\377\3771" # Uses: 13
"etag" # Uses: 15
"\011\011\011\011\011\011\011\000\000" # Uses: 12
"\010\000\000\000" # Uses: 11
###### End of recommended dictionary. ######
Done 1617992 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.oMEIDa0Ev3 corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.z6iD6A9cAW corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\031" # Uses: 975
"\253tb\000" # Uses: 965
"\001\000\004\014" # Uses: 1051
"\376\377\377\377\377\377\377\377" # Uses: 950
"\377\376\377\271" # Uses: 997
"s\000" # Uses: 1010
"\377\377\377\377\377\377\377\023" # Uses: 934
"\263\000\000\000\000\000\000\000" # Uses: 908
"\000\000\000\000\000\000\000S" # Uses: 910
"\377\003" # Uses: 933
"\010\000" # Uses: 911
"\274\377\377\000" # Uses: 914
"\001\000\000\000\000\000\001\357" # Uses: 888
"\011j" # Uses: 856
"\000N(\366" # Uses: 876
"s\000\000\000\000\000\000\000" # Uses: 873
"\000\000\003\363" # Uses: 865
"\002\000\000\000\000\000\000\000" # Uses: 865
"\000\000\000\000\000\000\000\344" # Uses: 875
"\000\000\372u" # Uses: 932
"\006UUUUUUU" # Uses: 893
"\000\377\377\256" # Uses: 911
"j\002\000\000\000\000\000\000" # Uses: 843
"\036\000\000\000\000\000\000\000" # Uses: 836
"I\007\000\000" # Uses: 846
"R\000\000\000\000\000\000\000" # Uses: 813
"\377\244\245#" # Uses: 759
"\352\000\000\000\000\000\000\000" # Uses: 813
"\306\004\000\000\000\000\000\000" # Uses: 793
"Q\377\000\000" # Uses: 795
"\001\000\000\000\000\000\000\274" # Uses: 772
"\037\000\000\000\000\000\000\000" # Uses: 711
"\025\000\000\000\000\000\000\000" # Uses: 739
"\000\000\000\000\000\000\0000" # Uses: 751
"\371\376\020\000" # Uses: 749
"H\000\000\000\000\000\000\000" # Uses: 718
"\000\202\202\026" # Uses: 677
"\034\006\000\000" # Uses: 713
"\001\000\000\000" # Uses: 696
"\000\000\000\000\000\000\001\250" # Uses: 670
"\367\007\000\000\000\000\000\000" # Uses: 670
"\377\377\377\004" # Uses: 646
"\000(" # Uses: 660
"\000)c\346" # Uses: 657
"\377\026" # Uses: 636
"\260\002\003\000" # Uses: 556
"\007," # Uses: 522
",\007\000\000" # Uses: 534
"0\002\000\000" # Uses: 516
"\001\000\000\000\000\000)h" # Uses: 461
"R\377\020\000" # Uses: 477
"\377\377\377\005" # Uses: 462
"\377'" # Uses: 481
"\225\004\000\000\000\000\000\000" # Uses: 466
"\001ts:" # Uses: 456
"b\000" # Uses: 500
"\377go\333" # Uses: 421
"N\000" # Uses: 428
"\24101\000" # Uses: 426
"\004\000" # Uses: 396
"\273\375,\000" # Uses: 409
"\320\000\000\000\000\000\000\000" # Uses: 408
"\025\3707\000" # Uses: 377
"F\000\000\000\000\000\000\000" # Uses: 370
"\001\000\000\000\000\000\000'" # Uses: 349
"\000\377\374\365" # Uses: 362
"i\000\000\000\000\000\000\000" # Uses: 354
"\377\036\374g" # Uses: 352
"\377\017]\335" # Uses: 301
"\000\000\000\000\000\000\004x" # Uses: 298
"\004\364" # Uses: 298
"\000\000\000\000\000\000\003>" # Uses: 273
"\001\000\377\277" # Uses: 253
"\324\006\000\000" # Uses: 231
"\377\001" # Uses: 164
"\002\330" # Uses: 170
"\001\000\000\000\000\000\000\014" # Uses: 39
"\377nc\371" # Uses: 2
###### End of recommended dictionary. ######
Done 1850326 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.z6iD6A9cAW corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.DPx02lIoQu corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\000\035" # Uses: 560
"\012\000\000\000" # Uses: 564
"\000\000\000\022" # Uses: 532
"UTH\000" # Uses: 539
"\377\377\377\377\377\377\377\017" # Uses: 556
"\000\000\000\000\000\000\007\304" # Uses: 490
"\001\000\000\020" # Uses: 504
"\001\000\000\000\000\000\000\214" # Uses: 491
"\011\000" # Uses: 480
"\346\000" # Uses: 493
"\000\000\000\005" # Uses: 474
"J\000\000\000\000\000\000\000" # Uses: 467
"\000\000\000\000\000\000\000'" # Uses: 504
"\006-\000\000" # Uses: 446
"\235\000\000\000" # Uses: 446
"\314\017\000\000" # Uses: 476
"\000\000\000\000\000\000\000\014" # Uses: 481
"\224\000\000\000\000\000\000\000" # Uses: 446
"\022\000" # Uses: 464
"\377\377\377\012" # Uses: 465
"\377\377\377\377\377\377\377\257" # Uses: 446
"K\006\000\000\000\000\000\000" # Uses: 450
"\022\000\000\000" # Uses: 396
"\264\017\000\000" # Uses: 381
"\001\000\000\000\000\000\000P" # Uses: 399
"\001\000\017\357" # Uses: 402
"4\001\000\000\000\000\000\000" # Uses: 408
"\027\010\000\000\000\000\000\000" # Uses: 396
"\377\377\002\365" # Uses: 368
"\000\005" # Uses: 387
"\001\000\003o" # Uses: 351
"\000\000\000\000\000\004\253<" # Uses: 306
"\001\000\000\000\000\000\000\351" # Uses: 318
"\212\000\000\000" # Uses: 303
"\015\000\000\000\000\000\000\000" # Uses: 296
"\243\000\000\000\000\000\000\000" # Uses: 285
"G\000\000\000\000\000\000\000" # Uses: 292
"\002\252\252\252\252\252\252\253" # Uses: 300
"\005\002\000\000\000\000\000\000" # Uses: 276
"\377\377\377\010" # Uses: 271
"r:\000\000" # Uses: 302
"\377\377\377\001" # Uses: 273
"\237\000\000\000" # Uses: 265
"\000\000\000\000\000\000\0002" # Uses: 269
"0\231" # Uses: 264
"\000\000\000\000\000\000\002\341" # Uses: 225
"\305\000\000\000\000\000\000\000" # Uses: 218
"\001\326" # Uses: 227
"\004\000\000\000" # Uses: 211
"\275\017" # Uses: 252
"\010\265" # Uses: 208
"\016\000" # Uses: 156
"\000\000\000\000\000\000\000\012" # Uses: 186
"\367\012" # Uses: 181
"\023\372" # Uses: 159
"j\000\000\000" # Uses: 149
"\377\377\377\377\377\377\007\240" # Uses: 149
"\017\000" # Uses: 145
"\001\000\023w" # Uses: 128
"\001\000\000\000\000\000\000m" # Uses: 166
"\205\000" # Uses: 125
"\037\373" # Uses: 103
"\001\000\000\027" # Uses: 112
"\026\025" # Uses: 95
"\377\377\377\377\377\377\377J" # Uses: 98
"\001HTT" # Uses: 76
"\020\000\000\000\000\000\000\000" # Uses: 79
"\031\000\000\000\000\000\000\000" # Uses: 78
"\234\033\000\000" # Uses: 63
"\377\377\377\377\377\377\377\376" # Uses: 60
"\377\377\377\377\377\377\377#" # Uses: 68
"\010\025" # Uses: 49
"W\023\000\000" # Uses: 55
"\317\034" # Uses: 48
"d\000\000\000\000\000\000\000" # Uses: 36
"\001\000\000\026" # Uses: 40
"\017\000\000\000\000\000\000\000" # Uses: 33
"\377\377\377\022" # Uses: 4
###### End of recommended dictionary. ######
Done 3045298 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.DPx02lIoQu corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.bgrPtl5Qol corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#15578099	REDUCE cov: 134 ft: 575 corp: 148/15695b lim: 4096 exec/s: 145589 rss: 42Mb L: 434/1747 MS: 1 EraseBytes-
#15716700	REDUCE cov: 134 ft: 575 corp: 148/15691b lim: 4096 exec/s: 145525 rss: 42Mb L: 39/1747 MS: 1 EraseBytes-
#15748122	REDUCE cov: 134 ft: 575 corp: 148/15689b lim: 4096 exec/s: 145815 rss: 42Mb L: 432/1747 MS: 2 PersAutoDict-EraseBytes- DE: "\003\000"-
#15907668	REDUCE cov: 134 ft: 575 corp: 148/15688b lim: 4096 exec/s: 145941 rss: 42Mb L: 56/1747 MS: 1 EraseBytes-
#15914027	REDUCE cov: 134 ft: 575 corp: 148/15687b lim: 4096 exec/s: 146000 rss: 42Mb L: 201/1747 MS: 4 ChangeByte-ShuffleBytes-EraseBytes-CopyPart-
#15923583	REDUCE cov: 134 ft: 575 corp: 148/15686b lim: 4096 exec/s: 146087 rss: 42Mb L: 35/1747 MS: 1 EraseBytes-
#15946782	REDUCE cov: 134 ft: 575 corp: 148/15683b lim: 4096 exec/s: 146300 rss: 42Mb L: 269/1747 MS: 4 ShuffleBytes-ChangeBinInt-ChangeBinInt-EraseBytes-
#16012445	REDUCE cov: 134 ft: 575 corp: 148/15681b lim: 4096 exec/s: 145567 rss: 42Mb L: 384/1747 MS: 3 ChangeByte-CopyPart-EraseBytes-
#16039557	REDUCE cov: 134 ft: 575 corp: 148/15671b lim: 4096 exec/s: 145814 rss: 42Mb L: 262/1747 MS: 2 ChangeASCIIInt-EraseBytes-
#16209754	REDUCE cov: 134 ft: 575 corp: 148/15670b lim: 4096 exec/s: 146033 rss: 42Mb L: 48/1747 MS: 2 ChangeBit-EraseBytes-
#16268265	REDUCE cov: 134 ft: 575 corp: 148/15654b lim: 4096 exec/s: 146560 rss: 42Mb L: 631/1747 MS: 1 EraseBytes-
#16274953	REDUCE cov: 134 ft: 575 corp: 148/15653b lim: 4096 exec/s: 146621 rss: 42Mb L: 268/1747 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#16301263	REDUCE cov: 134 ft: 575 corp: 148/15644b lim: 4096 exec/s: 146858 rss: 42Mb L: 218/1747 MS: 5 CrossOver-ChangeBinInt-ShuffleBytes-ChangeBit-EraseBytes-
#16448515	REDUCE cov: 134 ft: 575 corp: 148/15638b lim: 4096 exec/s: 146861 rss: 42Mb L: 184/1747 MS: 2 EraseBytes-CopyPart-
#16454586	REDUCE cov: 134 ft: 575 corp: 148/15632b lim: 4096 exec/s: 146915 rss: 42Mb L: 212/1747 MS: 1 EraseBytes-
#16613225	REDUCE cov: 134 ft: 575 corp: 148/15628b lim: 4096 exec/s: 147019 rss: 42Mb L: 120/1747 MS: 4 ChangeBit-EraseBytes-ChangeBit-PersAutoDict- DE: "\021\000\000\000"-
#16658216	REDUCE cov: 134 ft: 575 corp: 148/15624b lim: 4096 exec/s: 146124 rss: 42Mb L: 166/1747 MS: 1 EraseBytes-
#16777216	pulse  cov: 134 ft: 575 corp: 148/15624b lim: 4096 exec/s: 147168 rss: 42Mb
#17006307	REDUCE cov: 134 ft: 575 corp: 148/15622b lim: 4096 exec/s: 146606 rss: 42Mb L: 945/1747 MS: 1 EraseBytes-
#17045253	REDUCE cov: 134 ft: 575 corp: 148/15621b lim: 4096 exec/s: 146941 rss: 42Mb L: 37/1747 MS: 1 EraseBytes-
#17153704	REDUCE cov: 134 ft: 575 corp: 148/15616b lim: 4096 exec/s: 146612 rss: 42Mb L: 379/1747 MS: 1 EraseBytes-
#17171801	REDUCE cov: 134 ft: 575 corp: 148/15612b lim: 4096 exec/s: 146767 rss: 42Mb L: 197/1747 MS: 2 ChangeByte-EraseBytes-
#17543814	REDUCE cov: 134 ft: 575 corp: 148/15605b lim: 4096 exec/s: 147427 rss: 42Mb L: 113/1747 MS: 3 InsertByte-CMP-EraseBytes- DE: "\001\000\000\000\000\000\000\011"-
#17761949	DONE   cov: 134 ft: 575 corp: 148/15605b lim: 4096 exec/s: 146792 rss: 42Mb
###### Recommended dictionary. ######
"\001\000" # Uses: 37824
"\001\000\000\000" # Uses: 37579
"\000\000\000\000" # Uses: 37311
"\377\377" # Uses: 37883
"\005\000\000\000\000\000\000\000" # Uses: 35874
"\001\000\000\006" # Uses: 37482
"\377\377\377\377\377\377\377\001" # Uses: 35448
"\000\000\000\000\000\000\000\020" # Uses: 35639
"\377\000" # Uses: 37420
"\011\000\000\000" # Uses: 37430
"\000\000" # Uses: 37839
"\001\000\000\031" # Uses: 37089
"\003\000" # Uses: 37747
"\017\000\000\000\000\000\000\000" # Uses: 35545
"i\000\000\000" # Uses: 37306
"\014\000" # Uses: 37260
"\377\377\377\026" # Uses: 37042
"\006\000\000\000\000\000\000\000" # Uses: 35674
"\000\000\000\000\000\000\000\336" # Uses: 35457
"\037\000\000\000" # Uses: 37056
"\001\000\000\000\000\000\000\000" # Uses: 34995
"\377\023" # Uses: 36787
"\376\377\377\377\377\377\377\377" # Uses: 34926
"\377\377\377\377\377\377?\001" # Uses: 34994
"\377\006" # Uses: 37067
"\000)" # Uses: 36323
"\021\000" # Uses: 36219
"\377\377\377\377\377\377\377\216" # Uses: 33853
"\377\377\377\377\377\377\377\002" # Uses: 32607
"\371\377\377\377\377\377\377\177" # Uses: 32926
"\000\000\000\000\000\000\000\000" # Uses: 32641
"\377\377\377\377\377\377\377\007" # Uses: 31583
"\000\000\000\000\000\000\000\031" # Uses: 31366
"\377\377\377\377\377\377\377\377" # Uses: 31155
"\000\000\000\000\000\000\000\016" # Uses: 29365
"\001@\000\000\000\000\000\000" # Uses: 28864
"\256\024\000\000\000\000\000\000" # Uses: 27287
"\014\000\000\000\000\000\000\000" # Uses: 26874
"\001\000\000\000\000\000\000B" # Uses: 24276
"\007\000" # Uses: 25311
"\000\016" # Uses: 24777
"\377\377\377i" # Uses: 22580
"\001\000\000\011" # Uses: 20253
"\000\000\000\000\000\000@\000" # Uses: 17689
"\006\377\377\377\377\377\377\377" # Uses: 17474
"\021\000\000\000" # Uses: 16290
"\001X" # Uses: 15164
"\010\000" # Uses: 14220
"\377+" # Uses: 9573
"\323\000\000\000" # Uses: 7493
"\001\000\000\000\000\000\000\014" # Uses: 6789
"{\000\000\000" # Uses: 5346
"\001\000\000\000\000\000\000\011" # Uses: 340
###### End of recommended dictionary. ######
Done 17761949 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.bgrPtl5Qol corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.IvEYYRBqi3 corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"ttio" # Uses: 326
"W\377\377\377" # Uses: 325
"proxy-authenticent-lengt%" # Uses: 259
"set-coco$ki$kie" # Uses: 308
"trre" # Uses: 333
"proxy-g" # Uses: 321
"trie" # Uses: 333
"\001\000\000\000\000\000\000\005" # Uses: 282
"\377\377\377\377\377\377\377\023" # Uses: 295
"tate" # Uses: 299
"\377\377\377\034" # Uses: 281
"\001\000\000\000\000\000\000\013" # Uses: 279
"\001\000\000\001" # Uses: 270
"\005UUUUUUU" # Uses: 270
"tkoding" # Uses: 249
"prox" # Uses: 233
"\376\377\377\377\377\377\377\376" # Uses: 241
"tn" # Uses: 257
"loc" # Uses: 215
"dnun" # Uses: 206
"\001\000\000\035" # Uses: 199
"\000\000\000\000\000\000\003%" # Uses: 202
"\313\230U\360" # Uses: 207
"sgoogle.co" # Uses: 201
"\377\377\377\377\377\377\377y" # Uses: 190
"\006\000" # Uses: 189
"\016\000\000\000\000\000\000\000" # Uses: 186
"enont" # Uses: 191
"1fon" # Uses: 214
"\0013" # Uses: 181
"\021\000\000\000" # Uses: 187
"\216\377\377\377" # Uses: 166
"fae" # Uses: 185
"\011\000\000\000" # Uses: 168
"\001\000\000\002" # Uses: 160
"\377\377\377\377\377\377\377N" # Uses: 161
"tior" # Uses: 168
"ti$k" # Uses: 164
"\000\000\000\025" # Uses: 156
"proxy-au" # Uses: 154
"\025\000\000\000" # Uses: 152
"\377\377\377\377\377\377\377(" # Uses: 138
"~\377\377\377\377\377\377\370" # Uses: 128
"tran" # Uses: 138
"\001\000\000\000\000\000\000\023" # Uses: 128
"\377\377\377\377\377\377\377\242" # Uses: 105
"\012\252\252\252\252\252\252\252" # Uses: 117
"\377\377\377\377\377\377\377\007" # Uses: 122
"transf`r--" # Uses: 117
"\003\000\000\000" # Uses: 123
"tr`te" # Uses: 91
"tiol" # Uses: 102
"\007\000\000\000" # Uses: 99
"\000\000\000\004" # Uses: 86
"tfo." # Uses: 82
"tt" # Uses: 85
"s*te" # Uses: 85
"\022\000" # Uses: 86
"\000\000\000\006" # Uses: 80
"set-cv" # Uses: 59
"transfei" # Uses: 55
"\377\377\377\215" # Uses: 67
"tfon" # Uses: 65
"1fo" # Uses: 50
"\012\000\000\000\000\000\000\000" # Uses: 55
"\371\377\377\377\377\377\377\177" # Uses: 60
"\000\000\000W" # Uses: 39
"tioi" # Uses: 43
"tiot" # Uses: 35
"\215\236\003\263" # Uses: 45
"\001\010" # Uses: 38
"\217\376\377\377" # Uses: 41
"okie" # Uses: 35
"set-t" # Uses: 16
"set-" # Uses: 12
"rse" # Uses: 5
"\220\377\377\377" # Uses: 10
"\001\003" # Uses: 2
###### End of recommended dictionary. ######
Done 1555560 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.IvEYYRBqi3 corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.DxVi5LcmEf corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"hntd" # Uses: 1479
"\377\377\37721" # Uses: 1448
"--" # Uses: 1397
"\377\001" # Uses: 1430
"\000\000\000\000\000\000\000\004" # Uses: 1414
"\377\377\377\251" # Uses: 1353
"\001-" # Uses: 1328
"g\205r\005" # Uses: 1341
"\377\377\377\002" # Uses: 1337
"1031 3%te::" # Uses: 1293
"\000\000\000\024" # Uses: 1264
"\001\001Loc\304 t" # Uses: 1307
"\377\377\377\377\377\377\377:" # Uses: 1332
"\377\377\377\000" # Uses: 1321
"\013-\013\013" # Uses: 1315
"\377\377\377\377\377\377\377\022" # Uses: 1203
"\377\377\377\006" # Uses: 1239
"h\250Wtp:/\234ey=\344o\374\366" # Uses: 1189
"\377\377\377\377\377\377\3772" # Uses: 1201
"\000\000\000\226" # Uses: 1239
"h\250Wtp:/key=\344o\374\366" # Uses: 1143
"!T\347\346\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\031 \347\347g\347\347\347\347[\347\347\347\347[\377onTio" # Uses: 1078
"\251\252\252\252\252\252\252\002" # Uses: 1153
"\377\377\006\321" # Uses: 1180
"\001\000\001," # Uses: 1192
"h4n:" # Uses: 1179
"!T\347\353\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\031 \347\347\347\347\347\347\347[\347\347\347\347[\377onT'io" # Uses: 1031
"\012Ba6" # Uses: 1131
"!T\347\353\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\031 \347\347\347\347\347\347\347[\347\347:\347[\377onTio" # Uses: 1010
"S6\3136\000\000\000\000" # Uses: 1103
"3tiba" # Uses: 1027
"!T\347\353\347\347\347\347\347\247\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\031 \347\347\347\347\347\347\347[\347\347\347\347[\377onTio" # Uses: 922
"\377\377\377\377\377\377\007J" # Uses: 955
"h44h" # Uses: 956
"h\250Wtp:/key=nTWt" # Uses: 928
"\001\2136R" # Uses: 853
"no;" # Uses: 837
"\242\242\377" # Uses: 800
"\350\017\000\000\000\000\000\000" # Uses: 822
"&c)e\337nound  b" # Uses: 836
"httpkey=\344\366\374" # Uses: 791
"\377p\377\3772" # Uses: 703
"\377\377\377\377\377\377\3775" # Uses: 692
"\377\377\377\377\377\377\377\007" # Uses: 687
"\242\242\242\242\242\242 2" # Uses: 647
"\005\000\000\000\000\000\000\000" # Uses: 616
"\223\000\000\000\000\000\000\000" # Uses: 698
"\205\000\000\000\000\000\000\000" # Uses: 616
"\001\000\000\000\000\000\000\010" # Uses: 620
"-11031 3\261Le" # Uses: 589
"\013\013\013\013\013                                oki\264\264\264\264\264\264\264" # Uses: 472
"f\002" # Uses: 518
"\377\377\377\0166" # Uses: 498
"5\001" # Uses: 456
"\377\377\377\377\377\377\377\010" # Uses: 434
"\001\000" # Uses: 368
"\377\377\377\377\377\377\377L" # Uses: 408
"\304\377\377\377\377\377\377\3775\376\377\377\377\377\225ttp:/\377\275\344\366\374" # Uses: 351
"\242\242\242\242^a 1" # Uses: 379
"\220\003" # Uses: 369
"\333\377\377\3776" # Uses: 347
"\225\000\000\000\000\000\000\000" # Uses: 334
"\242\242\242\377\242\242 1" # Uses: 340
"\023\000\000\000\000\000\000\000" # Uses: 297
"\221\003\000\000" # Uses: 317
"3\001\000\000" # Uses: 254
"oconJ" # Uses: 249
")\217\003" # Uses: 295
"!T\347\353\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\347\031 \347\347\347\347\347\347\347[\347\347\347\347*\377onTio" # Uses: 229
"\005\007" # Uses: 259
"\240\377" # Uses: 161
"\013\013\023" # Uses: 88
"htoned" # Uses: 39
"\377\377$\3776" # Uses: 28
",\000\000\000" # Uses: 10
"\377\377\377\3776" # Uses: 16
"\000\000\000\000\000\000\000\026" # Uses: 11
"\377\377\013\345" # Uses: 2
###### End of recommended dictionary. ######
Done 3971656 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.DxVi5LcmEf corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.psywbLhSDB corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"100 Cojtinue\377" # Uses: 1000
"\322\205\216\350" # Uses: 990
"\243\321\001U" # Uses: 993
"\021\000\000\000\000\000\000\000" # Uses: 1004
"\005\000" # Uses: 1012
"1\010\010\010" # Uses: 929
"0\204\223\253" # Uses: 864
"2 L\233\221\230\213\221\213\322n\272geth: 0 Length: 1" # Uses: 852
"q\001\000\000\000\000\000\000" # Uses: 851
"\353\033\026B" # Uses: 897
"K\245s\270" # Uses: 909
"TUUUUUU\005" # Uses: 864
"w/e\336" # Uses: 883
"\222\000\000\000\000\000\000\000" # Uses: 845
"\377\377\377\003" # Uses: 817
"\377\377\377\021" # Uses: 793
"\000\000\000\022" # Uses: 801
"\244\211" # Uses: 744
"\216\376\377\377" # Uses: 775
"q(;\263" # Uses: 752
"W\333\301\263" # Uses: 736
"0j0%" # Uses: 728
"\377\377\377\006" # Uses: 727
"n-" # Uses: 725
"\360#V\007" # Uses: 680
"\377\377\377\377\377\377\377\010" # Uses: 734
"\2440" # Uses: 655
"\025\015\241\252" # Uses: 663
"\011\000\000\000" # Uses: 681
"$1" # Uses: 664
"\001\000\000\003" # Uses: 724
"\2442" # Uses: 676
"\377\377\377\377\377\377\377\012" # Uses: 623
"\317\355" # Uses: 629
"\377 \372K" # Uses: 647
"1\363" # Uses: 604
"\2444" # Uses: 592
":\000\000\000\000\000\000\000" # Uses: 531
"\2641" # Uses: 593
"\325$}\341" # Uses: 537
"0 ontenengt1" # Uses: 549
"\215\376\377\377" # Uses: 551
"1 L\233\221\230\213\221\213\322n\272geth: 0 Length: 1" # Uses: 514
"\371v\\\316" # Uses: 499
"9O\266" # Uses: 527
"5\210l\277" # Uses: 458
"\017\362\370O" # Uses: 478
"m\012\237\327" # Uses: 429
"\244\306" # Uses: 429
"\377\377\377\377\377\377\016\313" # Uses: 437
"\313^\231\260" # Uses: 412
"\204N\254\017" # Uses: 424
"k:X\030" # Uses: 395
"4\000\000\000\000\000\000\000" # Uses: 402
"\315\010\272\254" # Uses: 350
"\000\000\000\000\000\000\000\004" # Uses: 342
"\351\004-\217" # Uses: 322
"\377\377\377\377\377\377\377\205" # Uses: 317
"\014\000\000\000\000\000\000\000" # Uses: 299
"49`" # Uses: 285
"pr" # Uses: 299
"\357\221\216\325" # Uses: 283
"\244~" # Uses: 277
"\177\377\377\377\377\377\377\377" # Uses: 252
"\377\021" # Uses: 289
"1\026" # Uses: 205
"X\333\301\263" # Uses: 208
"1 \322n\272geth: 0" # Uses: 197
"\000\000\000\000\000\000\001\271" # Uses: 149
" \000\000\000\000\000\000\000" # Uses: 176
"0 1.00 2  OK" # Uses: 140
"nK" # Uses: 145
"5\2353\205" # Uses: 126
"\244\025" # Uses: 126
"\011\252\252\252\252\252\252\252" # Uses: 100
"\377\377\377\377\377\377\001l" # Uses: 93
"1\013" # Uses: 65
"\330\237" # Uses: 53
###### End of recommended dictionary. ######
Done 2274967 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.psywbLhSDB corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.f2SY3KKdE1 corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
#51302036	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 450017 rss: 42Mb L: 133/459 MS: 2 CopyPart-EraseBytes-
#51768663	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 450162 rss: 42Mb L: 35/459 MS: 2 EraseBytes-ChangeBinInt-
#51872610	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 447177 rss: 42Mb L: 132/459 MS: 2 ChangeBit-EraseBytes-
#52756146	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 450907 rss: 42Mb L: 30/459 MS: 1 EraseBytes-
#53077900	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 449812 rss: 42Mb L: 97/459 MS: 4 CrossOver-EraseBytes-InsertByte-CrossOver-
#53093636	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 449946 rss: 42Mb L: 91/459 MS: 1 EraseBytes-
#53094392	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 449952 rss: 42Mb L: 90/459 MS: 1 EraseBytes-
#53127869	REDUCE cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 450236 rss: 42Mb L: 129/459 MS: 2 ChangeByte-EraseBytes-
#54217649	DONE   cov: 364 ft: 1264 corp: 336/20Kb lim: 4096 exec/s: 448079 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\001" # Uses: 80981
"\000\000\000\000\000\000\000\000" # Uses: 80292
"\377\377\377\377" # Uses: 81670
"\000\000\000\000" # Uses: 81260
"\000\000" # Uses: 81321
"\001\000" # Uses: 80939
"\022\000\000\000\000\000\000\000" # Uses: 80570
"\001\000\000\000\000\000\000\002" # Uses: 80463
"\377\377" # Uses: 81921
"\001\000\000\000\000\000\000\000" # Uses: 80332
"9\000\000\000\000\000\000\000" # Uses: 80718
"\002\000\000\000\000\000\000\000" # Uses: 80680
"\377\377\377\377\377\377\377\010" # Uses: 80396
"\377\377\377\377\377\377\377\377" # Uses: 80953
"\001\000\000\000" # Uses: 81376
"\004\000\000\000\000\000\000\000" # Uses: 80810
"\010\000\000\000\000\000\000\000" # Uses: 80287
"\001\000\000\000\000\000\000\207" # Uses: 80367
"\006\000\000\000\000\000\000\000" # Uses: 80617
"=\000\000\000\000\000\000\000" # Uses: 80839
"\000\000\000\000\000\000\000\014" # Uses: 80298
"i\000\000\000\000\000\000\000" # Uses: 79958
"chromium.ori" # Uses: 76983
"\000\000\000\000\000\000\000\011" # Uses: 79728
"chromium.urg" # Uses: 76381
"chromium.org" # Uses: 76778
"\007\000\000\000\000\000\000\000" # Uses: 79723
"\001\000\000\000\000\000\000\001" # Uses: 79339
"\001\000\000\000\000\000\000k" # Uses: 79747
"\005\000\000\000\000\000\000\000" # Uses: 79868
"chromium.ovg" # Uses: 75981
",\000" # Uses: 80047
"\020\000\000\000\000\000\000\000" # Uses: 79329
"\000\000\000\000\000\000\000\006" # Uses: 79233
"\377\377\377\211" # Uses: 79296
"h\000\000\000" # Uses: 79773
"\000\000\000\000\000\000\000\214" # Uses: 78741
"\001\000\000\004" # Uses: 79419
"@\000\000\000\000\000\000\000" # Uses: 78299
"\021\000\000\000\000\000\000\000" # Uses: 78330
"chromium.or\006" # Uses: 75214
"chropium.org" # Uses: 75140
"chrom\221\212m.or\006" # Uses: 75201
"\001\007" # Uses: 78240
"\027\000\000\000\000\000\000\000" # Uses: 77556
"\001:" # Uses: 78087
"\0005" # Uses: 78522
"A\000\000\000\000\000\000\000" # Uses: 77498
"\377\377\377\377\377\377\377\037" # Uses: 77235
"\033\000\000\000\000\000\000\000" # Uses: 77760
"\037\000\000\000\000\000\000\000" # Uses: 77596
"\237\377\377\377" # Uses: 77132
"\357\377\377\377" # Uses: 74253
"\000\000\000\000\000\000\000\016" # Uses: 73638
"\001\017" # Uses: 73252
"\000\000\000\376" # Uses: 67573
"\365\377\377\377" # Uses: 67286
"\373\377\377\377" # Uses: 67045
"chr\000\007\000\000\377.\000" # Uses: 57899
"chr\000\000\000\000\373.\000" # Uses: 53038
"chr\000\000\000\004\377.\000" # Uses: 52240
"chr\000\000\000\000\377\001\000" # Uses: 48351
"chr\000\377\000\000\377.\000" # Uses: 34324
"\000\004" # Uses: 34111
"\374\000\000\000" # Uses: 20538
"c\377\027\000\000\000\000\377.\000" # Uses: 18409
"chr\000\000\000\000\377.\000" # Uses: 14615
"chr*\000\000\000\377.\000" # Uses: 9240
###### End of recommended dictionary. ######
Done 54217649 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.f2SY3KKdE1 corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.Wmu9KeK05E corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"\302\211" # Uses: 1747
"NotAft" # Uses: 1758
"'\000\000\000" # Uses: 1772
"Seque" # Uses: 1671
"BlockedSPKIeNer" # Uses: 1540
"\376\377\377\177\000\000\000\000" # Uses: 1598
"\177\377\377\377\377\377\377\370" # Uses: 1717
"\377\001" # Uses: 1759
"\377\377\377\377\377\377\377\016" # Uses: 1629
"\001R" # Uses: 1656
"&\000\000\000" # Uses: 1653
"\001\000\000\000\016\202AC" # Uses: 1589
"\001\000\000\000\000\000\000\013" # Uses: 1612
"Vequ#ence" # Uses: 1568
"on" # Uses: 1778
"Block" # Uses: 1624
"L)" # Uses: 1622
"N\357\277\275\357\277\275\357" # Uses: 1499
"Ner" # Uses: 1630
"Sequenme" # Uses: 1517
"\001\000\000\000\000\000\000S" # Uses: 1546
"\377\377\376l" # Uses: 1568
"Vers" # Uses: 1490
"\377\377\337\312" # Uses: 1550
"\377\377\377\012" # Uses: 1590
"SeSPKIeNer" # Uses: 1452
"\377\377\377\377\377\377\377$" # Uses: 1532
"3\000\000\000\000\000\000\000" # Uses: 1511
"Vee" # Uses: 1541
"BlockedWPKIeCont" # Uses: 1273
"\002\000\000\000" # Uses: 1389
"\377\377\377\377\377\377\377E" # Uses: 1238
"\0154" # Uses: 1304
"]\377\377\377" # Uses: 1341
"\200\377\377\377\377\377\377\377" # Uses: 1258
"Blocke\357\277" # Uses: 1215
"SIeNer" # Uses: 1258
"\377\377\377\377\377\377\377\022" # Uses: 1197
"\001\000\000\001" # Uses: 1296
"B0=36854775807, -0, 1e--0/, 184467440737Blocke\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275" # Uses: 941
"B036854775807, -0,, 1844674407370NotAfter" # Uses: 981
"\354\006\000\000\000\000\000\000" # Uses: 1215
"[\000\000\000\000\000\000\000" # Uses: 1216
"\000\231" # Uses: 1243
"\007\000" # Uses: 1211
"\247\000\000\000" # Uses: 1215
"Veeqr" # Uses: 1069
"\377\377\377\377\377\377\377\002" # Uses: 1057
"CottTennype" # Uses: 1001
"Bleence" # Uses: 1061
"BlockedS" # Uses: 952
"\011x57ont3" # Uses: 960
"B036854775" # Uses: 927
"\221\000\000\000\000\000\000\000" # Uses: 951
"B5=3685477,58`7, -0, 1\357\277\275\357\277\275\357\277\275\357\277" # Uses: 749
"B03685473685477" # Uses: 885
"\000\000\000\004" # Uses: 849
"\000\000\000\367" # Uses: 839
"Veeqrsion" # Uses: 753
"B0=36854775807, -0, 1e-!\357\277\2750/, 184467440737Blocke\357\277" # Uses: 687
"Sequ#en" # Uses: 774
"Sequ#" # Uses: 820
"[equs" # Uses: 795
"\265\001\000\000\000\000\000\000" # Uses: 648
"ilockedS" # Uses: 589
"|\003\000\000\000\000\000\000" # Uses: 595
"B036854775807, -0G 1e-40/, 18446 1e-400,s" # Uses: 445
"Veeqr7, -" # Uses: 533
"B0=36854\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275\357\277\275" # Uses: 452
"B0=36854" # Uses: 433
"\000\000\000\331" # Uses: 359
"BlockedntentTypeContent" # Uses: 325
"\001\014" # Uses: 286
"B034775807, -0,, 184467440" # Uses: 173
"\377\377\377\377\377\377\3776" # Uses: 104
"\012\000\000\000\000\000\000\000" # Uses: 95
">\002\000\000\000\000\000\000" # Uses: 8
"apNpame" # Uses: 0
###### End of recommended dictionary. ######
Done 5716871 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.Wmu9KeK05E corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.FNgg3hcLke corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#1963477	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53066 rss: 42Mb L: 593/1600 MS: 1 EraseBytes-
#1970806	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53265 rss: 42Mb L: 187/1600 MS: 4 CMP-EraseBytes-InsertRepeatedBytes-PersAutoDict- DE: "0\000\000\000\000\000\000\000"-"\000\000\000\360"-
#1975501	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53391 rss: 42Mb L: 168/1600 MS: 5 CrossOver-ChangeASCIIInt-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#1982019	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53568 rss: 42Mb L: 167/1600 MS: 3 CopyPart-InsertByte-EraseBytes-
#2011795	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 52941 rss: 42Mb L: 163/1600 MS: 1 EraseBytes-
#2023997	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53263 rss: 42Mb L: 588/1600 MS: 2 ShuffleBytes-EraseBytes-
#2043416	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 52395 rss: 42Mb L: 610/1600 MS: 4 ChangeBit-CrossOver-ChangeByte-EraseBytes-
#2047746	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 52506 rss: 42Mb L: 162/1600 MS: 5 PersAutoDict-ChangeByte-CopyPart-CopyPart-EraseBytes- DE: "\013\000\000\000\000\000\000\000"-
#2073094	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53156 rss: 42Mb L: 578/1600 MS: 3 EraseBytes-PersAutoDict-CMP- DE: "\252\252\252\252\252\252\252\012"-"\377\377\377\377\377\377\377g"-
#2078965	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53306 rss: 42Mb L: 161/1600 MS: 1 EraseBytes-
#2097152	pulse  cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 52428 rss: 42Mb
#2228402	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 53057 rss: 42Mb L: 1570/1600 MS: 2 InsertRepeatedBytes-EraseBytes-
#2423293	REDUCE cov: 187 ft: 589 corp: 101/25Kb lim: 4096 exec/s: 52680 rss: 42Mb L: 450/1600 MS: 1 EraseBytes-
#2545703	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53035 rss: 42Mb L: 586/1600 MS: 5 ShuffleBytes-ShuffleBytes-EraseBytes-CrossOver-PersAutoDict- DE: "\000\000\000\360"-
#2552476	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53176 rss: 42Mb L: 582/1600 MS: 3 CrossOver-InsertRepeatedBytes-EraseBytes-
#2553483	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53197 rss: 42Mb L: 560/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377\377\377\377g"-
#2558231	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53296 rss: 42Mb L: 519/1600 MS: 3 ChangeBit-CMP-EraseBytes- DE: "\000\000\000\000\000\000\000\037"-
#2579803	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53745 rss: 42Mb L: 482/1600 MS: 2 EraseBytes-InsertRepeatedBytes-
#2621863	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53507 rss: 42Mb L: 385/1600 MS: 5 EraseBytes-ChangeByte-EraseBytes-ChangeBit-CrossOver-
#2781438	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53489 rss: 42Mb L: 1568/1600 MS: 5 EraseBytes-ShuffleBytes-EraseBytes-ChangeASCIIInt-CrossOver-
#2911050	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53908 rss: 42Mb L: 96/1600 MS: 2 ChangeBit-EraseBytes-
#3258322	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53415 rss: 42Mb L: 153/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\360"-
#3269569	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53599 rss: 42Mb L: 142/1600 MS: 2 ChangeBinInt-EraseBytes-
#3269625	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53600 rss: 42Mb L: 131/1600 MS: 1 EraseBytes-
#3290075	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53935 rss: 42Mb L: 129/1600 MS: 5 EraseBytes-CMP-InsertByte-PersAutoDict-InsertByte- DE: "\000\000\000\000\000\000\000\000"-"\012\252\252\252\252\252\252\252"-
#3608013	REDUCE cov: 187 ft: 589 corp: 101/24Kb lim: 4096 exec/s: 53850 rss: 42Mb L: 577/1600 MS: 3 CopyPart-ChangeBinInt-EraseBytes-
#3708355	NEW    cov: 187 ft: 590 corp: 102/26Kb lim: 4096 exec/s: 53744 rss: 42Mb L: 1600/1600 MS: 2 ChangeASCIIInt-PersAutoDict- DE: "\001\000\000\000"-
#3892886	NEW    cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 54067 rss: 42Mb L: 1600/1600 MS: 1 ChangeBit-
#4017055	REDUCE cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 54284 rss: 42Mb L: 277/1600 MS: 4 PersAutoDict-EraseBytes-EraseBytes-CrossOver- DE: "\013\000\000\000\000\000\000\000"-
#4031072	REDUCE cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 53747 rss: 42Mb L: 269/1600 MS: 2 InsertRepeatedBytes-EraseBytes-
#4194304	pulse  cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 54471 rss: 42Mb
#4324839	REDUCE cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 54060 rss: 42Mb L: 249/1600 MS: 2 CMP-EraseBytes- DE: "\001\000\000\000\000\000\000\015"-
#4331161	REDUCE cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 54139 rss: 42Mb L: 245/1600 MS: 2 CMP-EraseBytes- DE: "\000\000\000\000\000\000\000\001"-
#4896458	REDUCE cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 54405 rss: 42Mb L: 229/1600 MS: 2 ChangeASCIIInt-EraseBytes-
#4904555	REDUCE cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 53896 rss: 42Mb L: 225/1600 MS: 2 CMP-EraseBytes- DE: "\010\000"-
#5604682	REDUCE cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 53891 rss: 42Mb L: 224/1600 MS: 2 EraseBytes-InsertByte-
#6511032	DONE   cov: 187 ft: 591 corp: 103/27Kb lim: 4096 exec/s: 53810 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 16303
"htuA" # Uses: 15999
"\020\000\000\000\000\000\000\000" # Uses: 16156
"\377\377" # Uses: 16333
"\000\000\000\000\000\000\000\003" # Uses: 15930
"\000\000\000\000\000\000\000\017" # Uses: 16080
"\001\000" # Uses: 15955
"\000\002\000\000" # Uses: 16194
"Auth" # Uses: 16367
"\000\000\000\000\000\000\000\300" # Uses: 16112
"\377\376\377\000\000\000\000\000" # Uses: 16310
"\001\000*nDQ\330\361" # Uses: 16095
"\377\377\377\377\377\377\377\010" # Uses: 16098
"\000\000\000\000\000\000\000\006" # Uses: 15988
"\377\377\377\377" # Uses: 15971
"\001\034" # Uses: 15956
"\013\000\000\000\000\000\000\000" # Uses: 16113
"\012\252\252\252\252\252\252\252" # Uses: 15952
"\001\000\000\000" # Uses: 16008
"\000\000\000\000" # Uses: 15902
"\001\000\000\000\000\000\000\037" # Uses: 15919
"\000\000\000\000\000\000\000\007" # Uses: 15859
"\355\220qUn*\000\000" # Uses: 16035
"\001\000\000\000\000\000\000\004" # Uses: 15871
"`\003\000\000\000\000\000\000" # Uses: 16026
"\377\377\377\357" # Uses: 15943
"!\001\000\000\000\000\000\000" # Uses: 15864
"\002\000\000\000\000\000\000\000" # Uses: 15672
"\252\252\252\252\252\252\252\012" # Uses: 15657
"\021\000" # Uses: 15833
"\377\377\377\377\377\377\377\007" # Uses: 15677
"\000\000\000\000\000\000\000\000" # Uses: 15762
"\000\000\000\360" # Uses: 13398
"\001\000\000\000\000\000\000\010" # Uses: 12567
"0\000\000\000\000\000\000\000" # Uses: 10693
"\377\377\377\377\377\377\377g" # Uses: 10301
"\000\000\000\000\000\000\000\037" # Uses: 9287
"\001\000\000\000\000\000\000\015" # Uses: 4941
"\000\000\000\000\000\000\000\001" # Uses: 4814
"\010\000" # Uses: 3605
###### End of recommended dictionary. ######
Done 6511032 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.FNgg3hcLke corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.aC5UZXvLkC corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#6734969	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58564 rss: 43Mb L: 427/2943 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\001"-
#6877305	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58780 rss: 43Mb L: 422/2943 MS: 1 EraseBytes-
#6892491	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58910 rss: 43Mb L: 192/2943 MS: 1 EraseBytes-
#6920079	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58644 rss: 43Mb L: 305/2943 MS: 3 EraseBytes-ChangeASCIIInt-CopyPart-
#6922626	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58666 rss: 43Mb L: 368/2943 MS: 2 CopyPart-EraseBytes-
#6931890	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58744 rss: 43Mb L: 400/2943 MS: 4 CopyPart-InsertRepeatedBytes-EraseBytes-CopyPart-
#6934079	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58763 rss: 43Mb L: 386/2943 MS: 4 ChangeBit-ShuffleBytes-InsertByte-EraseBytes-
#7051866	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58765 rss: 43Mb L: 529/2943 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\017"-
#7072964	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58941 rss: 43Mb L: 141/2943 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#7073575	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58946 rss: 43Mb L: 366/2943 MS: 1 EraseBytes-
#7085936	REDUCE cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 59049 rss: 43Mb L: 137/2943 MS: 1 EraseBytes-
#7087371	DONE   cov: 428 ft: 734 corp: 142/19Kb lim: 4096 exec/s: 58573 rss: 43Mb
###### Recommended dictionary. ######
"\022\000\000\000\000\000\000\000" # Uses: 11774
"\016\000\000\000" # Uses: 12202
"\377\377\377\377\376\377\377\377" # Uses: 11554
"\377\377" # Uses: 12552
"*\316\000\000\000\000\0005\377\377\000\010\377]" # Uses: 10967
"\026\006\010+\006\001\005\005\007\031" # Uses: 11520
"\001\000\000\000\000\000\000\021" # Uses: 11911
"\000\000" # Uses: 12609
"\000\000\000\000\000\000\000\017" # Uses: 11668
"\015!\001\001\204\206H\206\367\020\004\001\204\267\011\000\000\2015\377\377\322\377\377\377\377\337+\377\377\000\322\377" # Uses: 9432
"\001\000\000\000\000\000\000\000" # Uses: 11787
"\000\003" # Uses: 12359
"\201\000" # Uses: 12216
"\016\006" # Uses: 12349
"2\000\000" # Uses: 12173
"\001\000\000%" # Uses: 11945
"\000\000\000\000\000\000\000:" # Uses: 11455
"\000=" # Uses: 11860
"\003\015\035\377\377\377\377\377\377\377\004\377\377\377\004\377\377\377\377\377\004\377\377\377\377\377\377\377\001" # Uses: 9358
"\000\000\000\037" # Uses: 11541
"\001\005\005\007\031\003\015" # Uses: 11172
"\000\006" # Uses: 11609
"\017\000\000 " # Uses: 11220
"\352\201\000\201&\001\247\247\247\247\000\002\003\303\000\000\000\000YY\247YYYY\247\247\247\2470\247\247\247\247\000\000\000\000\000\004\215\000\000\000\000\000\000\000\000\0009\247\247\247\247\000\000\000YY\247YYY" # Uses: 7873
"\377\377\377\377\377\377\377\001" # Uses: 11017
"\006\000\000\000" # Uses: 11177
"\377\011" # Uses: 11372
"\000\226" # Uses: 11420
"J\245R\251T*\225J" # Uses: 10700
"G\003\000\000\000\000\000\000" # Uses: 10627
"\201\000\000\000" # Uses: 10911
"\376\377\377\000\367\377\376\377\367\377\376.\377\377\377\377\377\001~\001.\223\377\377\377\376\377\377\377\000\367\377\376\377\367\377\376\000\000\377\377\377\376\377\377\377E\367\377\377\376\377\377\377\000\367\377\376\377\367\377\376\000\000" # Uses: 7801
"\013\000\000\000\000\000\000\000" # Uses: 10427
"\001CC\000\207\316\304C" # Uses: 10113
"\000\000\000\000\000\000\000\000" # Uses: 10196
"\200\000" # Uses: 10366
"\011\000" # Uses: 10476
"\377\377\377\005" # Uses: 10044
"\015\000\000\000" # Uses: 9981
"\376\377\377\305" # Uses: 9943
"\202\002\002\0002\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\001\005\005\007\031\003\015\000\000\000\000\000\000\000\000\000\000\000j\000\000\000\000\000\000\000\000\000" # Uses: 6927
"\003\000" # Uses: 9694
"\200\377\377\377\377\377\377\377" # Uses: 9234
"\000\000\000\000\000\000\000\327" # Uses: 8899
"\376\377\377\377\377\377\377\177" # Uses: 9026
"\363\000" # Uses: 8919
"\002\000" # Uses: 8812
"\000\310" # Uses: 8878
"\015\012\000\000\000\000\000\000\000\012" # Uses: 8101
"*\000\000\000\000\000\000\000" # Uses: 7972
"\336\002\000\000\000\000\000\000" # Uses: 7775
"\377\307" # Uses: 7929
"\031\000\000\000" # Uses: 7676
"l\001\000\376\000\000\367\376\377\367\376\377\377\377\001~\001l\001\000\376\000\000\367\376\377\367\376\377\377\377\001~\001.\377\377\377\377\377\377\377\377\001~\001.\377\377\377\377\376\377\377\377\000\367\377\376\377\367\377\376." # Uses: 5410
"\023\377\377\377\377\000\377\345]\245\377\177\177\177\177\177\177\245\377" # Uses: 6285
"\005\007\031\003\015\022\232\255\343\000\377\377\377\000\321\377\321\377" # Uses: 6072
"\352\201\000\201&\001\247\247\247\247\000\002\015Y\247\247\247\2470\247\247\247\000\000\303\000\000\247\247\247\247Y\247\247\247\2439\247\247\247\2479\246\247\247\247CYY\247\247\247\2439\247\247\247\247&\001\247\247\247\247" # Uses: 5003
"j\002\000\000\000\000\000\000" # Uses: 6684
"\001\000\000\000\000\000\000\001" # Uses: 6388
"\015y" # Uses: 6523
"\022\000" # Uses: 5704
"\377\377\377\300" # Uses: 4439
"\177\000" # Uses: 2685
"\000\000\000\000\000\000\000\004" # Uses: 2158
"\001\200" # Uses: 871
###### End of recommended dictionary. ######
Done 7087371 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.aC5UZXvLkC corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.vL7FzZ4DrX corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\036\000" # Uses: 31950
"\000\000\000\000\000\000\000\004" # Uses: 32000
"us" # Uses: 32046
"U\004\016" # Uses: 32240
"A\000\000\027" # Uses: 32002
"\005\000\000\000\000\000\000\000" # Uses: 31721
"\014\000\000`" # Uses: 32127
"\001\014" # Uses: 31824
"\000\005" # Uses: 31981
" \000\000\012" # Uses: 31791
"@\000\000\000\000\000\000\000" # Uses: 31354
"\201\000\000\011" # Uses: 31754
"\007\000\000\000\000\000\000\000" # Uses: 31543
"\016\000\000 " # Uses: 31684
"U\004\004" # Uses: 31823
"\021\000\000\000\000\000\000\000" # Uses: 31412
"ug" # Uses: 31412
"\017\000\000 " # Uses: 31449
"\034\000" # Uses: 31106
"U\004\012" # Uses: 31581
"0zO" # Uses: 31209
"mzm" # Uses: 30965
"\022\000\000@" # Uses: 31128
"U\004\277" # Uses: 31166
"zs" # Uses: 31146
"\013\000\000@" # Uses: 31003
"\037\000\000\005" # Uses: 31337
"0p" # Uses: 30786
"\007fffffff" # Uses: 30387
"m\003" # Uses: 30659
"\023U\006" # Uses: 30290
"UY" # Uses: 30591
"(\000\000\000\000\000\000\000" # Uses: 30362
"A\000\000\017" # Uses: 29991
"\002\000\000\240" # Uses: 30123
"U\004:" # Uses: 29963
"\377\377\377\377\377\377\377\007" # Uses: 30002
"\235\001" # Uses: 29956
"[\004\006" # Uses: 29761
"\235\001\000\000" # Uses: 29879
"\017\000\000\000\000\000\000\000" # Uses: 29440
"\000\000\000\000\000\000\000\012" # Uses: 29301
"\001\000\000\000\000\000\000\021" # Uses: 29510
"\377\377\377\377\377\377\377\016" # Uses: 28943
"\377\377\377\017" # Uses: 29064
"\011\000\000" # Uses: 29440
"\377\377\377\377\377\377\377\"" # Uses: 29015
"\003\377\377\377\377\377\377\377" # Uses: 28646
"\377\030" # Uses: 28913
"ca\0021\0230\021\006\003l" # Uses: 28472
"californi" # Uses: 28140
"u\272" # Uses: 27820
"0Oz_" # Uses: 27161
"\012\000\000\000" # Uses: 27245
"\200\000\000\033" # Uses: 26545
"\021\000\000 " # Uses: 26251
"U=\006" # Uses: 25888
"\001\000\375\320" # Uses: 25147
"\201\000\000\036t\377\377\377\210\210\210\210\210" # Uses: 25144
"u?" # Uses: 25177
"#i" # Uses: 22071
"\027\000\000\000\000\000\000\000" # Uses: 21981
"U\004\026" # Uses: 21907
"!\000\000\021" # Uses: 21352
"cala1\016\240\005\004" # Uses: 20036
"\201\000\000\007" # Uses: 19912
"\000\020" # Uses: 19875
"@\000\000\032" # Uses: 17464
"0Or" # Uses: 16469
"\240\000\000\005" # Uses: 14198
"0ol" # Uses: 14264
"\000\000\000\000\000\000\000\034" # Uses: 13851
"\377\377\377\377\377\377\377o" # Uses: 13447
"\377\377\377\377\377\377\000\026" # Uses: 12032
"ca0ifornia" # Uses: 4554
"np" # Uses: 2852
"\030\000\000 " # Uses: 590
"californi\\" # Uses: 627
###### End of recommended dictionary. ######
Done 50157305 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.vL7FzZ4DrX corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.5NpmBU1AeI corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#43951325	NEW    cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 426711 rss: 43Mb L: 467/467 MS: 4 ShuffleBytes-ChangeBinInt-CopyPart-CopyPart-
#44215351	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 429275 rss: 43Mb L: 122/467 MS: 1 EraseBytes-
#44303555	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 425995 rss: 43Mb L: 125/467 MS: 4 PersAutoDict-InsertByte-EraseBytes-EraseBytes- DE: "f\000\000\000\000\000\000\000"-
#44366007	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 426596 rss: 43Mb L: 150/467 MS: 2 EraseBytes-PersAutoDict- DE: "\177\000\000\000\000\000\000\000"-
#44382298	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 426752 rss: 43Mb L: 165/467 MS: 1 EraseBytes-
#44437378	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 427282 rss: 43Mb L: 61/467 MS: 5 ChangeBit-ChangeASCIIInt-EraseBytes-ChangeASCIIInt-EraseBytes-
#45421719	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 428506 rss: 43Mb L: 28/467 MS: 1 EraseBytes-
#45585894	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 426036 rss: 43Mb L: 125/467 MS: 5 ChangeASCIIInt-ChangeBinInt-InsertRepeatedBytes-EraseBytes-PersAutoDict- DE: "f\000\000\000\000\000\000\000"-
#45784346	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 427891 rss: 43Mb L: 123/467 MS: 2 ChangeBinInt-EraseBytes-
#45849860	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 428503 rss: 43Mb L: 88/467 MS: 4 ChangeBinInt-EraseBytes-PersAutoDict-EraseBytes- DE: "QNCA"-
#46038289	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 426280 rss: 43Mb L: 59/467 MS: 4 ChangeBit-EraseBytes-InsertByte-ChangeBit-
#46117063	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 427009 rss: 43Mb L: 105/467 MS: 4 InsertByte-PersAutoDict-CopyPart-EraseBytes- DE: "R\000\000\000\000\000\000\000"-
#46141042	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 427231 rss: 43Mb L: 150/467 MS: 4 PersAutoDict-CopyPart-ChangeBinInt-EraseBytes- DE: "\177\000\000\000\000\000\000\000"-
#46190037	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 427685 rss: 43Mb L: 125/467 MS: 5 EraseBytes-ChangeBit-EraseBytes-ChangeBinInt-PersAutoDict- DE: "f\000\000\000\000\000\000\000"-
#46560175	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 427157 rss: 43Mb L: 84/467 MS: 3 EraseBytes-ChangeByte-CMP- DE: "=\000\000\000\000\000\000\000"-
#46854157	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 425946 rss: 43Mb L: 149/467 MS: 2 ChangeBit-EraseBytes-
#47577930	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 424802 rss: 43Mb L: 99/467 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#48158108	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 426177 rss: 43Mb L: 103/467 MS: 3 ShuffleBytes-EraseBytes-InsertByte-
#48547115	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 425851 rss: 43Mb L: 292/467 MS: 2 EraseBytes-CMP- DE: "\377\377\377\377\377\377\000\015"-
#48582369	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 426161 rss: 43Mb L: 58/467 MS: 4 ShuffleBytes-ChangeBit-ChangeBinInt-EraseBytes-
#48874726	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 424997 rss: 43Mb L: 153/467 MS: 2 EraseBytes-PersAutoDict- DE: "\202\000\000\000\000\000\000\000"-
#48895617	REDUCE cov: 721 ft: 1828 corp: 638/79Kb lim: 4580 exec/s: 425179 rss: 43Mb L: 32/467 MS: 1 EraseBytes-
#49627068	REDUCE cov: 724 ft: 1834 corp: 639/79Kb lim: 4580 exec/s: 424162 rss: 43Mb L: 42/467 MS: 1 CopyPart-
#49662758	REDUCE cov: 724 ft: 1834 corp: 639/79Kb lim: 4580 exec/s: 424468 rss: 43Mb L: 84/467 MS: 5 ChangeASCIIInt-ChangeByte-CMP-EraseBytes-PersAutoDict- DE: "\"\"#\""-"=\000\000\000\000\000\000\000"-
#50105691	REDUCE cov: 724 ft: 1834 corp: 639/79Kb lim: 4580 exec/s: 424624 rss: 43Mb L: 332/467 MS: 3 EraseBytes-ChangeBinInt-ChangeASCIIInt-
#50466495	REDUCE cov: 724 ft: 1834 corp: 639/79Kb lim: 4580 exec/s: 424088 rss: 43Mb L: 96/467 MS: 4 ChangeBinInt-ChangeBinInt-InsertByte-EraseBytes-
#51214735	DONE   cov: 724 ft: 1834 corp: 639/79Kb lim: 4580 exec/s: 423262 rss: 43Mb
###### Recommended dictionary. ######
"nmmm" # Uses: 119616
"\377\377\377\377\377\377\377\377" # Uses: 120085
"\001\000\000\000\000\000\000\000" # Uses: 119867
"\377\377\377\377\377\377\377\275" # Uses: 119579
"\012\000\000\000\000\000\000\000" # Uses: 119208
"\002\000\000\000\000\000\000\000" # Uses: 119457
"2\000\000\000\000\000\000\000" # Uses: 119637
"ONCA" # Uses: 119001
"\000\000\000\000\000\000\000\027" # Uses: 119272
"\011\000\000\000\000\000\000\000" # Uses: 118486
"\000\000\000\000\000\000\000:" # Uses: 117788
"PNCA" # Uses: 118135
"\000\000\000\000\000\000\000\000" # Uses: 117767
"\221\000\000\000\000\000\000\000" # Uses: 116783
"92\000\000" # Uses: 116728
"QNCA" # Uses: 116415
"\000\000\000\031" # Uses: 115962
"\376\377\377\377\377\377\377\377" # Uses: 116308
"\001\000C\\" # Uses: 116271
"MCA," # Uses: 115936
"\377\377\377\377\377\377\377\213" # Uses: 115581
"nmmn" # Uses: 114062
"3\200nl" # Uses: 112875
"lmmn" # Uses: 111953
"\023\000\000\000\000\000\000\000" # Uses: 111877
"\377\377\376," # Uses: 112378
"QNC~" # Uses: 112250
"7\001\000\000\000\000\000\000" # Uses: 108510
"OCA{" # Uses: 108180
":\001\000\000\000\000\000\000" # Uses: 106960
"\000\000\000\000\000\000\000\010" # Uses: 105035
"R\000\000\000\000\000\000\000" # Uses: 104084
"\000\000\000\000\000\000\000\326" # Uses: 100978
"\320\377\377\247" # Uses: 81651
"\010\000\000\000\000\000\000\000" # Uses: 81773
"\007\000\000\000\000\000\000\000" # Uses: 73668
"\217\000\000\000\000\000\000\000" # Uses: 70110
"\177\000\000\000\000\000\000\000" # Uses: 66239
"OCAe" # Uses: 63637
"\317\000}\377" # Uses: 59896
"\274\001\000\000\000\000\000\000" # Uses: 59780
"f\000\000\000\000\000\000\000" # Uses: 52587
"\202\000\000\000\000\000\000\000" # Uses: 46112
"~\377\377\377\377\377\377\377" # Uses: 35495
"\274\001\000\000" # Uses: 28009
"\377\377\377\377\377\377\377\014" # Uses: 21862
"\003\000\000\000\000\000\000\000" # Uses: 14735
"=\000\000\000\000\000\000\000" # Uses: 8712
"\377\377\377\377\377\377\000\015" # Uses: 4774
"\"\"#\"" # Uses: 2730
###### End of recommended dictionary. ######
Done 51214735 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.5NpmBU1AeI corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.TAqUdLUZGX corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\025\000\000\000\000\000\000\000" # Uses: 5166
"\022\000\000\000\000\000\000\000" # Uses: 5174
"\001\000\000\000\000\000\000\361" # Uses: 5000
"\000\000\000\000\000\000\000W" # Uses: 5036
"4\000\000\000\000\000\000\000" # Uses: 5017
"\000\000\000\000\000\000\000\025" # Uses: 4988
"\377\377\377\377\377\377\377\\" # Uses: 5016
"\000\000\000\000\000\000\000\023" # Uses: 4818
"\001\000\000\000\000\000\000," # Uses: 4861
"*\000\000\000\000\000\000\000" # Uses: 4892
"VUUUUUUU" # Uses: 4683
"\377\377\377\377\377\377\377?" # Uses: 4755
"\001\000\000\000\000\000\000 " # Uses: 4751
"\377\377\377\377\377\377\377p" # Uses: 4604
"\001\000\000\000\000\000\000\020" # Uses: 4571
"\004\000" # Uses: 4716
"\000\000\000\000\000\000\000$" # Uses: 4521
"\036\000\000\000\000\000\000\000" # Uses: 4628
"\000\000\000\000\000\000\000\011" # Uses: 4523
"\001\000\000\000\000\000\000\200" # Uses: 4384
"\000\003" # Uses: 4596
"UUUUUUUU" # Uses: 4327
"!\000\000\000\000\000\000\000" # Uses: 4359
"'\000\000\000\000\000\000\000" # Uses: 4433
"\377\377\377\377\377\377\377\002" # Uses: 4320
"\376\377\377\377\377\377\377\377" # Uses: 4182
"\001\000\000\000\000\000\000\023" # Uses: 4299
"\001\000\000\000\000\000\000-" # Uses: 4333
")\000\000\000\000\000\000\000" # Uses: 4129
"\377\377\377\377\377\377\377\027" # Uses: 4286
"\004\000\000\000" # Uses: 4198
"\377\377\377\377\377\377\3772" # Uses: 4183
"/\321\000\000\000\000\000\000" # Uses: 4252
"\377\377\377\377\377\377\377\003" # Uses: 4048
"5\000\000\000\000\000\000\000" # Uses: 4094
"\000\000\000\000\000\000\000(" # Uses: 4118
"\011\000\000\000\000\000\000\000" # Uses: 4054
"\001\000\000\000\000\000\000\010" # Uses: 3958
"\001\000\000\000\000\000\000\017" # Uses: 3997
"\002\000" # Uses: 3863
"\003\000" # Uses: 3888
"P\000\000\000\000\000\000\000" # Uses: 3953
"\000\000\000\000\000\000\000@" # Uses: 3717
"\001\000\000\000\000\000\000\011" # Uses: 3759
"\027\000\000\000\000\000\000\000" # Uses: 3644
"TUUUUUUU" # Uses: 3582
"\023\000\000\000\000\000\000\000" # Uses: 3449
"\377\377\377\377\377\377\377\005" # Uses: 3433
"\000\000\000\000\000\000\000\033" # Uses: 3321
"\000\000\000\000\000\000\000\361" # Uses: 3318
"\030\000\000\000\000\000\000\000" # Uses: 3240
"\377\377\377\377\377\377\377\001" # Uses: 3016
"\013\000\000\000\000\000\000\000" # Uses: 3051
"\202\000\000\000\000\000\000\000" # Uses: 2991
"\001\000\000\000\000\000\001\034" # Uses: 3057
"2\000\000\000\000\000\000\000" # Uses: 2747
"G\004\000\000\000\000\000\000" # Uses: 2868
"\001\000\000\000\000\000\000\006" # Uses: 2775
"\007\377\377\377\377\377\377\377" # Uses: 2548
"\014\000\000\000\000\000\000\000" # Uses: 2471
"\377\377\377\377\377\377\377Z" # Uses: 2420
"\377\377\377\377\377\377\377\011" # Uses: 2304
"*\252\252\252\252\252\252\253" # Uses: 2281
"\377\377\377\377\377\377\377=" # Uses: 2213
"\033\000\000\000\000\000\000\000" # Uses: 2098
"/\000\000\000\000\000\000\000" # Uses: 2106
"\260\000\000\000\000\000\000\000" # Uses: 1933
"\000\000\000\000\000\000\000\024" # Uses: 2017
"\002\000\000\000" # Uses: 2055
"\177\377\377\377\377\377\377\370" # Uses: 1841
"\377\377\377\377\377\377\377\016" # Uses: 1849
"\001\000\000\000\000\000\000\003" # Uses: 1653
"^\000\000\000\000\000\000\000" # Uses: 1322
"\377\377\377\377\377\377\000\360" # Uses: 1097
"M\000\000\000\000\000\000\000" # Uses: 951
"\301\000\000\000\000\000\000\000" # Uses: 802
"\377\377\377\377\377\377\3776" # Uses: 206
"\000\000\000\000\000\000\000/" # Uses: 76
###### End of recommended dictionary. ######
Done 10751308 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.TAqUdLUZGX corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.OYg0mambbA corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"v\000\000\000\000\000\000\000" # Uses: 3476
"\001\000\000\000\000\000\000\021" # Uses: 3473
"0!0\011\006\005+\016\003\002\032\005\000\004\024z\376\355\212\333\224\037\213\\-\333\031\320I\\\257A\255|d" # Uses: 3496
"\000\200" # Uses: 3480
"=\005\000\000\000\000\000\000" # Uses: 3508
"\000\000\000\240" # Uses: 3470
"\004\000\000\000\000\000\000\000" # Uses: 3491
"\357\210-\210$]\032E<\271r\346\235u\221\374>\237\343\005" # Uses: 3440
"\377\177" # Uses: 3462
"\000\000\000\000\000\000\001s" # Uses: 3390
"\376\377\377\377\377\377\377\377" # Uses: 3346
"\273\021\203\002q|9\203\223r\357]p\352\275pcK%f" # Uses: 3360
"\000\000\000\000\000\000\000\003" # Uses: 3437
"0!0\011\006\005+\016\003\002\032\005\000\004\024\226\010\0224\243\277\024X\331\273%K\222\320\260n\336\277\335]" # Uses: 3279
"\005\000\000\000" # Uses: 3340
"\002N" # Uses: 3217
"\000\000\000\000\000\000\001\000" # Uses: 3119
"\001\000\000\000\377\377\377\377" # Uses: 3157
"TUUUUUU\001" # Uses: 3047
"\203\364\002?\326\003A;R\347\2207\2038\350\3340\371\352\307" # Uses: 2956
"+\006\001" # Uses: 2963
"D\024\000\000\000\000\000\000" # Uses: 2953
"\025\000\000\200" # Uses: 3007
"(\004\000\000\000\000\000\000" # Uses: 2933
"-d\372\260\270\332\001N\365\346\340h\376\207\245\262\215`M\323" # Uses: 2796
"\001\000\000\001" # Uses: 2950
"\020\000\000\000" # Uses: 2907
"\223\233\000\000\000\000\000\000" # Uses: 2945
"\001\263" # Uses: 2852
"U\377\377" # Uses: 2822
"\001\000\000\000\000\000\001\024" # Uses: 2824
"\001\000\000\000\000\000\012<" # Uses: 2690
"\000\000\000\000\000\000\000<" # Uses: 2669
"\000\000\000\000\000\000\011\024" # Uses: 2807
"\264J\006\000\000\000\000\000" # Uses: 2681
"o\001\000\000\000\000\000\000" # Uses: 2456
"\370\377\377\377\377\377\377\177" # Uses: 2491
"1s\000\000\000\000\000\000" # Uses: 2386
"]\001\000\000" # Uses: 2436
"\330\003\000\000\000\000\000\000" # Uses: 2295
"\377\377\377\377\377\377\3776" # Uses: 2282
"2\007" # Uses: 2199
"U\035$" # Uses: 2225
"\007\000\000\000\000\000\000\000" # Uses: 2213
"\000\000\000\000\000\000\005\215" # Uses: 2142
"\002\010" # Uses: 2135
"\324\001\000\000\000\000\000\000" # Uses: 2050
"\000\000\000\000\000\000\000\022" # Uses: 2000
"\001\024" # Uses: 2019
"\355\377\377\377" # Uses: 1940
"\377\377\377\326" # Uses: 1884
"\035d\000\000\000\000\000\000" # Uses: 1761
"\000\002\000\000" # Uses: 1831
"\000\000\000\000\000\000\000\006" # Uses: 1859
"\012\000\000\000\000\000\000\000" # Uses: 1792
"\203x\300^\022x\012\003;\255\035\312(\3517:z\276\237\023" # Uses: 1756
" \000\000\020" # Uses: 1489
"test \321\006\000\000rmediate ca" # Uses: 1495
"\001\000\001\222" # Uses: 1485
"\377\377\377\377\377\377\377x" # Uses: 1392
"\377\377\377\000" # Uses: 1460
"\377\377\377\377\377\377\000]" # Uses: 1401
"U\035\"" # Uses: 1295
"\021\000\000\000\000\000\000\000" # Uses: 1198
"!\002\000\000\000\000\000\000" # Uses: 1113
"8\243\000\000\000\000\000\000" # Uses: 928
"0!0\011\006\005+\016\003\002\032\005\000\004\024\322$lY\022B%\342\240\264\241w\347\240ZjFO4n" # Uses: 863
"t\000\000\000\000\000\000\000" # Uses: 812
"\325\000" # Uses: 784
"\000\000\000\000\000\000\001\243" # Uses: 746
"\001\000\000\000\000\000\000\035" # Uses: 571
"\225\001\000\000\000\000\000\000" # Uses: 553
"\377\376" # Uses: 516
"\000\000\000\000\000\000\002\363" # Uses: 420
"\353\017p\336\340\202\237Pp~a\251\312\257\017&U\001\322\214" # Uses: 339
"\001\000\000\000\000\000\002\260" # Uses: 309
"\001\000\000\020" # Uses: 210
"$\000\000\000\000\000\000\000" # Uses: 194
###### End of recommended dictionary. ######
Done 11475631 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.OYg0mambbA corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.zRsQ1OCsoz corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\017\000\000 " # Uses: 21926
"\000\000\000\000\000\000\000\004" # Uses: 21561
"!\000\000\020" # Uses: 21808
"]\000\000\000\000\000\000\000" # Uses: 21296
"\000\000\000\000\000\000\000v" # Uses: 21631
"U\035\036" # Uses: 21708
"\002\252\252\252\252\252\252\252" # Uses: 21258
"\000\000\000\004" # Uses: 21441
"\037\000\000\020" # Uses: 21494
"\003\000\000\000" # Uses: 21466
"2\000\000\000\000\000\000\000" # Uses: 21377
"#\000\000\000\000\000\000\000" # Uses: 21363
"\377\377\377\377\377\377\377\012" # Uses: 21419
"\001\000\000\312" # Uses: 21672
"U\000\000\000\000\000\000\000" # Uses: 21322
"\000\000\000\000\000\000\000:" # Uses: 21397
"T\000\000\000\000\000\000\000" # Uses: 21396
"\011\000\000\000\000\000\000\000" # Uses: 21365
"\377\377\377\377\377\377\377\377" # Uses: 21382
"\001\200" # Uses: 21549
"\000\000\000\000\000\000\000\000" # Uses: 21184
"_\000\000\015" # Uses: 21440
"U\035\037" # Uses: 21630
"\201\000" # Uses: 21555
"\000\001" # Uses: 21676
"+\006\001\005\005\007\001\001" # Uses: 21326
"U\035\016" # Uses: 21464
",\000\000\000\000\000\000\000" # Uses: 21132
"\377\377\377\377\377\377\377Y" # Uses: 21239
"\200\377\377\377\377\377\377\370" # Uses: 21199
"\377\377\377\377\377\377\377\177" # Uses: 21388
"\376\377\377\377\377\377\377\377" # Uses: 20994
"Q\035\017" # Uses: 21517
"\000\000\000\200" # Uses: 21531
"\377\377\377\377\377\377\377\006" # Uses: 21261
"\000\000\000\015" # Uses: 21584
"\177\000" # Uses: 21325
"\326\377\377\377" # Uses: 21234
"\376\377\377\376" # Uses: 21204
"W\035\037" # Uses: 21023
"\004\374" # Uses: 21117
"\000\000\000\000\000\000\000\013" # Uses: 20804
"\001\252\252\252\252\252\252\252" # Uses: 20982
"\026\000\000@" # Uses: 21170
"\005\000\000\000\000\000\000\000" # Uses: 20788
"\002\000\000\000" # Uses: 20826
"U\035%" # Uses: 20984
"~\377\377\377\377\377\377\377" # Uses: 20770
"S\000\000\000\000\000\000\000" # Uses: 20736
"\004\000\000\000\000\000\000\000" # Uses: 20457
"U\035\021" # Uses: 20915
"\377\377\377\377\377\377\001l" # Uses: 20443
"\000\000\000\006" # Uses: 20228
"\277\000\000\030" # Uses: 19888
"\237\000\000\000" # Uses: 20014
"\200\000\000\007" # Uses: 19448
"\200\000\000\002" # Uses: 19818
"\377\377\377\027" # Uses: 19207
"\301\000\000\036" # Uses: 18893
"\377\377\377\377" # Uses: 18741
"\036\000\000\000\000\000\000\000" # Uses: 18506
"\200\001\000\000\000\000\000\000" # Uses: 18207
"\377\377\377\377\377\377\000\200" # Uses: 17958
"w\000\000\000\000\000\000\000" # Uses: 17873
"\370\377\377\377\377\377\377\177" # Uses: 17771
"\272\001" # Uses: 18160
"S\035\023" # Uses: 17757
"*\206H\206\367\015\001\011\017" # Uses: 17387
"\273\003" # Uses: 17255
"\177\000\000\000" # Uses: 16117
"\027\000" # Uses: 15710
"\374\377\377\377" # Uses: 15449
"\001\272" # Uses: 15143
"\000\200" # Uses: 10282
"\201\000\000\006" # Uses: 9297
"\006\000\000\000" # Uses: 8741
"\000\000\000\000" # Uses: 6091
"\007\000\000\000" # Uses: 888
###### End of recommended dictionary. ######
Done 25818410 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.zRsQ1OCsoz corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.63vO0MDGf1 corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\376" # Uses: 20448
"\377\377\377\377\377\377\377\001" # Uses: 20399
"\377\377\377\377\377\377\377\377" # Uses: 20608
"\321\375" # Uses: 20768
"\376\377\377\377" # Uses: 20614
"\000\000\375\320" # Uses: 20811
"\377\377\377\377\377\377\377\000" # Uses: 20345
"!\000\000\020" # Uses: 20291
"\333\000\000\000\000\000\000\000" # Uses: 20545
"\001\000\000\000\000\000\000\034" # Uses: 20204
"\367\377\377\377\377\377\377\177" # Uses: 20399
"\003\000\000\000\000\000\000\000" # Uses: 20492
"\377\023" # Uses: 20628
"\000\000\000\024" # Uses: 20359
"VUUUUUU\005" # Uses: 20314
"\001\000\000\000\000\000\000\000" # Uses: 20532
"\001\000\000\000\000\000\000\001" # Uses: 20479
"\001\000\000\021" # Uses: 20493
"\370\000\000\000\000\000\000\000" # Uses: 20394
"\000\200" # Uses: 20345
"\374\320" # Uses: 20373
"\001\000\000\000\000\000\000\014" # Uses: 20217
"\001\000\000\000\000\001\243\036" # Uses: 20447
"\002\000\000\000\000\000\000\000" # Uses: 20052
"\377\377\377\177" # Uses: 20417
"\377\377\377\377 |\257\231" # Uses: 20053
"\000\000\000\000\000\000\000\000" # Uses: 20283
"\200\000" # Uses: 20617
"\000\000\000\000" # Uses: 20325
"\000\000\000\000\000\000\000\002" # Uses: 20174
"\001\000\000\000\000\000\000\004" # Uses: 20271
"\366\000" # Uses: 20035
"\377\377" # Uses: 20563
">\000\000\000" # Uses: 20114
"\022\000\000\000\000\000\000\000" # Uses: 20031
"\000\000\000\000\000\000\000\317" # Uses: 20150
"\351\000\000\000\000\000\000\000" # Uses: 20068
"\020\000\000 " # Uses: 20096
"\377\377\377\005" # Uses: 20164
"\001\000\000\000\000\000\000\010" # Uses: 20080
"\377\377\377\377" # Uses: 20205
"\376\377\377\377\377\377\377\377" # Uses: 20190
"\004\000\000\000\000\000\000\000" # Uses: 20008
"\216\000\000\000\000\000\000\000" # Uses: 19737
"\377\377\377\377\377\377\377\014" # Uses: 19913
"\005\000\000\000\000\000\000\000" # Uses: 20224
"\332\000" # Uses: 19948
"n\000\000\000" # Uses: 20108
"\001\000\000\000\000\000\000\002" # Uses: 19528
"\377\377\377\022" # Uses: 19974
"\200\000\000\000" # Uses: 20049
"\000\000\000\000\000\000\000\013" # Uses: 19604
"\001\000\000\200" # Uses: 19860
"\006\000\000\000\000\000\000\000" # Uses: 19467
"\000\000\001\202" # Uses: 19708
"\000\000\000\000\000\000\317\005" # Uses: 19354
"\000\000\377\376" # Uses: 19692
"\011\000\000\000\000\000\000\000" # Uses: 19387
"\007\000\000\000\000\000\000\000" # Uses: 19507
"<\000\000\000\000\000\000\000" # Uses: 19519
"\377\377\377\377\377\377\377\021" # Uses: 19410
"N\000\000\000" # Uses: 19358
"\000j" # Uses: 19596
"\377\377\377\377\377\377\377," # Uses: 18955
"\001\020" # Uses: 18810
"i\000" # Uses: 18708
"\000\000\000\000\000\000\000O" # Uses: 18490
"\017\000" # Uses: 18660
"\270\001\000\000\000\000\000\000" # Uses: 18119
"kj" # Uses: 18002
"\177\000" # Uses: 17269
"\377\377\377\377\377\377\377\312" # Uses: 16695
"\012\000\000\000\000\000\000\000" # Uses: 16694
"\377\177" # Uses: 16797
"&\001" # Uses: 15453
"\000\000\000\000\000\000\000\003" # Uses: 15700
"\320\375" # Uses: 13162
"\016\000\000\000\000\000\000\000" # Uses: 12577
###### End of recommended dictionary. ######
Done 17768891 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.63vO0MDGf1 corpus/parse_name`
```

