# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 85da52063634ed682160b7a24c6bae4b81f5cdd0
run: https://github.com/NDevTK/APIClient/actions/runs/50904906987 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 17
```
  Downloaded rustc_version v0.4.1
  Downloaded serde_spanned v1.1.1
  Downloaded rayon v1.12.0
  Downloaded zmij v1.0.21
  Downloaded num_cpus v1.17.0
  Downloaded cfg-if v1.0.4
  Downloaded proc-macro2 v1.0.106
  Downloaded equivalent v1.0.2
  Downloaded itoa v1.0.18
  Downloaded thiserror-impl v2.0.18
  Downloaded crossbeam-utils v0.8.21
  Downloaded clap v4.6.1
  Downloaded clap_derive v4.6.1
  Downloaded clap_lex v1.1.0
  Downloaded thiserror v2.0.18
  Downloaded strsim v0.11.1
  Downloaded fastrand v2.4.1
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded clap_builder v4.6.0
  Downloaded rayon-core v1.13.0
  Downloaded linux-raw-sys v0.12.1
   Compiling serde_core v1.0.228
   Compiling proc-macro2 v1.0.106
   Compiling quote v1.0.45
   Compiling unicode-ident v1.0.24
   Compiling crossbeam-utils v0.8.21
   Compiling libc v0.2.186
   Compiling utf8parse v0.2.2
   Compiling zmij v1.0.21
   Compiling anstyle-parse v1.0.0
   Compiling crossbeam-epoch v0.9.18
   Compiling syn v2.0.117
   Compiling serde v1.0.228
   Compiling is_terminal_polyfill v1.70.2
   Compiling getrandom v0.4.2
   Compiling thiserror v2.0.18
   Compiling colorchoice v1.0.5
   Compiling rayon-core v1.13.0
   Compiling anstyle-query v1.1.5
   Compiling camino v1.2.2
   Compiling anstyle v1.0.14
   Compiling rustix v1.1.4
   Compiling serde_json v1.0.150
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling bitflags v2.11.1
   Compiling linux-raw-sys v0.12.1
   Compiling strsim v0.11.1
   Compiling memchr v2.8.0
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.0
   Compiling winnow v1.0.3
   Compiling itoa v1.0.18
   Compiling cfg-if v1.0.4
   Compiling current_platform v0.2.0
   Compiling anyhow v1.0.102
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling clap_builder v4.6.0
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling either v1.16.0
   Compiling once_cell v1.21.4
   Compiling fastrand v2.4.1
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling tempfile v3.27.0
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 16.69s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.tzrMj36wDf corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 198
```
"\004\251\233\000" # Uses: 205
"\021\000\000\000\000\000\000\000" # Uses: 185
"\377\001" # Uses: 210
"\010\000\000\000" # Uses: 175
"\000\000\000\003" # Uses: 207
"\377\377\377\377\377\377\005\036" # Uses: 191
"\000\000\000\000\000\000\000\010" # Uses: 207
"\321\002" # Uses: 197
"\023\000\000\000\000\000\000\000" # Uses: 206
"Y\000\000\000\000\000\000\000" # Uses: 173
"\000\000\001\000" # Uses: 160
"\010\000\000\000\000\000\000\000" # Uses: 212
"\001\000\000\012" # Uses: 180
"\377\377\377\377\377\377\013\014" # Uses: 199
"\000\000\000\000\000\000\015p" # Uses: 184
"/;\000\000\000\000\000\000" # Uses: 143
"\001\000\000\001" # Uses: 179
"\353\000" # Uses: 165
"\377\377\377\377\377\377\377." # Uses: 168
"\005\000\000\000\000\000\000\000" # Uses: 166
"\000\001" # Uses: 140
"\377\377\017\000" # Uses: 134
"\015\000" # Uses: 154
"\000\000\000\000\000\000\000/" # Uses: 141
"$\000\000\000" # Uses: 160
".\000\000\000\000\000\000\000" # Uses: 142
"\000\000@\000" # Uses: 130
"\377\377\377\001" # Uses: 133
"\021\000" # Uses: 153
"\000\000\000\005" # Uses: 135
"\000 " # Uses: 134
"\032\000" # Uses: 115
"\377\373" # Uses: 89
"\000\000\000\000\000\000\0048" # Uses: 92
"\325\000\000\000" # Uses: 86
"=\000\000\000\000\000\000\000" # Uses: 110
"\001\000\000\000\000\000\000\212" # Uses: 81
"\001\000\000\000\000\000\000\005" # Uses: 84
"\000\000\000\000\000\000\000)" # Uses: 79
"\032\000\000\000\000\000\000\000" # Uses: 76
"\000\000\000\000\000\000\000\007" # Uses: 63
"\261\346\362\000" # Uses: 87
"\001\000" # Uses: 72
"L\002\000\000" # Uses: 56
"\001\000\000\000" # Uses: 79
"\000\000\000\000\000\000\001\372" # Uses: 66
"\012\000" # Uses: 80
"\377\007" # Uses: 68
"\001\004" # Uses: 55
"\006\000" # Uses: 56
"\001\000\000\000\000\000\373\370" # Uses: 63
"L\000\000\000\000\000\000\000" # Uses: 57
"\002\000\000\000" # Uses: 55
"\317\011\000\000\000\000\000\000" # Uses: 64
"\376\377\377\377\377\377\377\340" # Uses: 45
"{\000\000\000\000\000\000\000" # Uses: 48
"\000\000\000\000\000\000\000\373" # Uses: 35
"\376\377\377\377\377\377\377\037" # Uses: 40
"\022\000" # Uses: 42
"\000\000\000\000\000\000\014\014" # Uses: 34
"\013\000" # Uses: 43
"\377\377\377\377\377\377\377;" # Uses: 23
"\011\000" # Uses: 31
"\025\000\000\000" # Uses: 21
" \000\000\000" # Uses: 25
"\027\000\000\000\000\000\000\000" # Uses: 23
"\000\000\000\000\000\000\000\005" # Uses: 15
"x\002\000\000\000\000\000\000" # Uses: 21
"\337\377\377\377\377\377\377\377" # Uses: 22
"\000\000\000\000\000\00000" # Uses: 13
"\016\000" # Uses: 7
"\001\017" # Uses: 9
"\006\000\000\000\000\000\000\000" # Uses: 6
"\004\220" # Uses: 11
"\320[\000\000\000\000\000\000" # Uses: 4
"\000\004" # Uses: 1
"#\002\000\000\000\000\000\000" # Uses: 2
"\014\002\000\000\000\000\000\000" # Uses: 0
###### End of recommended dictionary. ######
Done 399757 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.tzrMj36wDf corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.WPOvw0eemz corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\314\371\376" # Uses: 1814
"\377\003" # Uses: 1838
" \000\000\020" # Uses: 1854
"\021\000\000 " # Uses: 1713
"\377\377\377\372" # Uses: 1732
"\023\000\000\000\000\000\000\000" # Uses: 1710
"\377\377\377\377" # Uses: 1707
"1\0150\013\006\003U\004\003\014\004root" # Uses: 1672
"\011\000" # Uses: 1725
"\000\000\000\000\000\000\000\027" # Uses: 1679
"\000\000\000\000\000\000\000\032" # Uses: 1683
"\370\377\377\377" # Uses: 1714
"\001\021" # Uses: 1651
"\034\000\000@" # Uses: 1648
"+\006\011\005\005\007\001\001" # Uses: 1630
"\024\000" # Uses: 1653
"C\002\000\000\000\000\000\000" # Uses: 1611
"\022\000\000\000" # Uses: 1675
"\001\000\000\000\000\000\0007" # Uses: 1655
"\001\013" # Uses: 1627
"\000\023" # Uses: 1554
"~\035\016" # Uses: 1680
"/\011\000\000" # Uses: 1501
",\003\000\000\000\000\000\000" # Uses: 1532
"\200\000\000\001" # Uses: 1522
"\377\377\377\003" # Uses: 1509
"\000\000\000\000\000\000\007\346" # Uses: 1442
"\377\377\377\013" # Uses: 1475
"+\006\001\015\005\007\001\001" # Uses: 1410
"0\015\006\006*\206H\206\367\015\001\001\013\005\000" # Uses: 1380
"1\0250\023\006\003U\004\003\014\014inte" # Uses: 1422
"\003\000" # Uses: 1418
"\022\001\000\000\000\000\000\000" # Uses: 1431
"\377\377\377\377\377\377\377\003" # Uses: 1463
"\001\000\000\000\000\000\000\027" # Uses: 1447
"\213\002\000\000\000\000\000\000" # Uses: 1361
"\001\000\000\000\000\000\002\213" # Uses: 1313
"\362\360\360\360\360\360\360\000" # Uses: 1393
"\376\376" # Uses: 1306
"\000\025" # Uses: 1310
"\313\003\000\000\000\000\000\000" # Uses: 1221
"1\0170\015\006\003U\004\023\014\006target" # Uses: 1161
"\377\377\377\023" # Uses: 1170
"\200\000\000\002" # Uses: 1205
"\001\000\000\000\000\000\000\020" # Uses: 1116
"\000\000\000\000\000\000\000\200" # Uses: 1153
"\001\026" # Uses: 1143
"\207\002" # Uses: 1125
"\376\377\377\372" # Uses: 1091
"\201\000\000\002" # Uses: 1102
"\001\006" # Uses: 1086
"\346\007\000\000\000\000\000\000" # Uses: 965
"\200\000" # Uses: 907
"?\000\000\000\000\000\000\000" # Uses: 942
"0\015\006\323*\206H\206\367\015\001\001\013\005\000" # Uses: 860
"'\000" # Uses: 860
"\000\024" # Uses: 776
"?\007\000\000\000\000\000\000" # Uses: 796
"\000\000\000\015" # Uses: 724
"\023\000\000@" # Uses: 722
"\000\000\000\024" # Uses: 748
"\214\002\000\000\000\000\000\000" # Uses: 726
"\000\000\000]" # Uses: 755
"0\015\006\006*\206H\206\367\001\001\015\013\005\000" # Uses: 731
"\000\000\000\000\000\000\012'" # Uses: 643
"\207\031\000\000\000\000\000\000" # Uses: 588
"\004\000\000\000" # Uses: 554
"\001\000\000\000\000\000\000\200" # Uses: 408
"\000=" # Uses: 337
"\177\000" # Uses: 294
"\001\000\000'" # Uses: 265
"\021\000" # Uses: 287
"&\000" # Uses: 209
"\000\000\000\001" # Uses: 197
"!\000\000\020" # Uses: 85
"\377\017" # Uses: 62
"\000\000\000\000" # Uses: 55
"\001\015" # Uses: 29
###### End of recommended dictionary. ######
Done 4635020 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.WPOvw0eemz corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.kEpx3Uc60b corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 121
```
#57686228	REDUCE cov: 448 ft: 855 corp: 233/8309b lim: 4096 exec/s: 640958 rss: 43Mb L: 11/133 MS: 4 InsertByte-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#59611496	REDUCE cov: 448 ft: 855 corp: 233/8308b lim: 4096 exec/s: 640983 rss: 43Mb L: 6/133 MS: 3 ChangeBit-PersAutoDict-EraseBytes- DE: "\003*"-
#60028723	REDUCE cov: 448 ft: 855 corp: 233/8307b lim: 4096 exec/s: 645470 rss: 43Mb L: 94/133 MS: 2 ChangeBinInt-EraseBytes-
#61620267	NEW    cov: 449 ft: 857 corp: 234/8315b lim: 4096 exec/s: 641877 rss: 43Mb L: 8/133 MS: 4 ChangeByte-PersAutoDict-CopyPart-CopyPart- DE: "\006\000\000\000"-
#64682910	NEW    cov: 452 ft: 860 corp: 235/8321b lim: 4096 exec/s: 646829 rss: 43Mb L: 6/133 MS: 3 CopyPart-CopyPart-ChangeBit-
#65348312	NEW    cov: 452 ft: 863 corp: 236/8416b lim: 4096 exec/s: 647012 rss: 43Mb L: 95/133 MS: 2 ChangeASCIIInt-CrossOver-
#65417481	REDUCE cov: 452 ft: 863 corp: 236/8415b lim: 4096 exec/s: 647697 rss: 43Mb L: 20/133 MS: 4 EraseBytes-InsertByte-CopyPart-ChangeBit-
#65613925	REDUCE cov: 452 ft: 863 corp: 236/8414b lim: 4096 exec/s: 643273 rss: 43Mb L: 11/133 MS: 4 ChangeBinInt-ChangeBit-EraseBytes-ChangeBinInt-
#66358916	REDUCE cov: 452 ft: 863 corp: 236/8413b lim: 4096 exec/s: 644261 rss: 43Mb L: 19/133 MS: 1 EraseBytes-
#67108864	pulse  cov: 452 ft: 863 corp: 236/8413b lim: 4096 exec/s: 645277 rss: 43Mb
#67781778	REDUCE cov: 452 ft: 863 corp: 236/8409b lim: 4096 exec/s: 645540 rss: 43Mb L: 10/133 MS: 2 EraseBytes-ChangeBit-
#67800380	REDUCE cov: 452 ft: 863 corp: 236/8407b lim: 4096 exec/s: 645717 rss: 43Mb L: 38/133 MS: 2 EraseBytes-ChangeBinInt-
#67918627	REDUCE cov: 452 ft: 863 corp: 236/8405b lim: 4096 exec/s: 646844 rss: 43Mb L: 93/133 MS: 2 ChangeByte-EraseBytes-
#68161238	REDUCE cov: 452 ft: 863 corp: 236/8403b lim: 4096 exec/s: 643030 rss: 43Mb L: 36/133 MS: 1 EraseBytes-
#71680117	REDUCE cov: 452 ft: 864 corp: 237/8537b lim: 4096 exec/s: 645766 rss: 43Mb L: 134/134 MS: 4 CopyPart-CrossOver-EraseBytes-InsertRepeatedBytes-
#72681854	REDUCE cov: 452 ft: 864 corp: 237/8536b lim: 4096 exec/s: 643202 rss: 43Mb L: 133/133 MS: 2 ChangeBit-EraseBytes-
#74246586	REDUCE cov: 452 ft: 864 corp: 237/8535b lim: 4096 exec/s: 645622 rss: 43Mb L: 7/133 MS: 2 EraseBytes-ChangeBit-
#75978832	REDUCE cov: 452 ft: 864 corp: 237/8531b lim: 4096 exec/s: 643888 rss: 43Mb L: 32/133 MS: 1 EraseBytes-
#77915952	DONE   cov: 452 ft: 864 corp: 237/8531b lim: 4096 exec/s: 643933 rss: 43Mb
###### Recommended dictionary. ######
"\017\000\000\000" # Uses: 126411
"\377\377\377\377\377\377\377\377" # Uses: 119830
"\001\000\000\000\000\000\000\000" # Uses: 120231
"\000\000\000\000\000\000\000\000" # Uses: 119883
"\000\000\000\000\000\000\000\016" # Uses: 120620
"\000\000\000\002" # Uses: 126060
"\020\000\000\000\000\000\000\000" # Uses: 120745
"\377\012" # Uses: 128404
"\000\000\000\000" # Uses: 126279
"\005\000\000\200" # Uses: 126832
"\377\377\377\377\377\377\377\000" # Uses: 119777
"\004\000\000\000\000\000\000\000" # Uses: 119575
"\001\000\000\000" # Uses: 125946
"_\000\000\000\000\000\000\000" # Uses: 119771
"\204\377\377\357" # Uses: 126962
"\376\377\377\377\377\377\377\377" # Uses: 120077
"&\003" # Uses: 127459
"\021\000\000 " # Uses: 126297
"\001\033" # Uses: 127730
"\037\000\000\020" # Uses: 125983
"\001\000\000\012" # Uses: 126136
"\012\350" # Uses: 127257
"\020\000\000 " # Uses: 126190
"\377\377\377\377" # Uses: 126066
"*\003" # Uses: 128324
"*D" # Uses: 127702
"*\002" # Uses: 127871
"\006\000\000\000" # Uses: 126576
"\016\000" # Uses: 128106
"\300\000\000\017" # Uses: 126274
"\001\000\000\000\000\000\000`" # Uses: 119815
"\012\000" # Uses: 127672
"!\000\000\020" # Uses: 126347
"8\000\000\000\000\000\000\000" # Uses: 119469
"\000\000\000\200" # Uses: 126219
"*{" # Uses: 127944
"+\003" # Uses: 127664
"\005\000" # Uses: 127832
"\003\000\000\000\000\000\000\000" # Uses: 119112
"$\000\000\000\000\000\000\000" # Uses: 118941
"\002\004" # Uses: 127817
"\001\000\000\000\000\000\000r" # Uses: 118955
"\007\000\000\000" # Uses: 125246
"\017\000" # Uses: 127401
"\005\000\000\000\000\000\000\000" # Uses: 118384
"\334\374" # Uses: 126785
"\001\035" # Uses: 124625
"*\004" # Uses: 110266
"0\004" # Uses: 94780
"*C" # Uses: 92877
"\235\003" # Uses: 92999
"[\000\000\000\000\000\000\000" # Uses: 86453
"\035\000\000\300" # Uses: 78577
"$\002" # Uses: 70148
"\001\000\000\000\000\000\0001" # Uses: 58686
"\000\000\000\015" # Uses: 62088
"\003*" # Uses: 48025
"!\000\000\032" # Uses: 30808
###### End of recommended dictionary. ######
Done 77915952 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.kEpx3Uc60b corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.9fTZETjLoH corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\001\334" # Uses: 5892
"\001\000\000\200" # Uses: 5872
"g\000\000\000\000\000\000\000" # Uses: 5968
"\350\000\000\000\000\000\000\000" # Uses: 5820
"\377\377\377\377\377\377\377\377" # Uses: 5978
"\000\000\000\000\000\000\000\223" # Uses: 5802
"\377\020" # Uses: 5962
"\000\000\000\000\001\000\000\000" # Uses: 5705
"\032\000\000\300" # Uses: 5786
"\002\000\000\000\000\000\000\000" # Uses: 5841
"1\0350\033\006\003U\004\003\014\024test intermediate cf" # Uses: 5583
"\377\377" # Uses: 5878
"@\000\000\014" # Uses: 5613
"\000\275" # Uses: 5717
"\001\000\000\000\000\000\000\003" # Uses: 5726
"\377\377\377\377\377\377\377\200" # Uses: 5573
"\332\004\000\000\000\000\000\000" # Uses: 5671
":\000\000\000\000\000\000\000" # Uses: 5824
"~\377\377\377\377\377\377\377" # Uses: 5660
"\376\377\377\377" # Uses: 5551
"\003\000\000\000" # Uses: 5659
"\004\000\000\000" # Uses: 5767
"ottp://example.com/foo.crl" # Uses: 5590
"\001\000\000\000\000\000\000\005" # Uses: 5544
"\377\377\377\377\377\377\377|" # Uses: 5623
"\377\377\377\377\377\377\377\201" # Uses: 5555
"\000&" # Uses: 5505
"\000\000\000\000\000\000\000\004" # Uses: 5499
"\000\000\000\000\000\000\000\002" # Uses: 5625
"\001\334" # Uses: 5515
"\377\377\377\326" # Uses: 5479
"\022\000" # Uses: 5488
"\377\377\377\377\377\377\377\007" # Uses: 5576
"r\356\014\000\000\000\000\000" # Uses: 5385
"\017\000\000 " # Uses: 5272
"\327\377\377\377" # Uses: 5351
"\000\000\000\000\000\000\000\266" # Uses: 5365
"\032\000\000\000\000\000\000\000" # Uses: 5412
"1\0350\033\006\003U\004\003\014\024u\035\036t intermediate ca" # Uses: 5200
"\035\000\000\000\000\000\000\000" # Uses: 5288
"\001\000\000\346" # Uses: 5329
"\376\377\377\377\377\377\377\377" # Uses: 5250
"\014\000" # Uses: 5191
"\223\000\000\000\000\000\000\000" # Uses: 5128
"\013\000" # Uses: 5009
"\001\000\000\031" # Uses: 5026
"\372\000\000\000" # Uses: 4931
"\000\000\000\000\000\000\001\022" # Uses: 4920
"R\000\000\000\000\000\000\000" # Uses: 4890
"\275\001" # Uses: 4731
"|\326\015\246\310g\335\000" # Uses: 4867
"\001\000st" # Uses: 4717
"\031\000\000\300" # Uses: 4673
"\377\177" # Uses: 4789
"\201\000" # Uses: 4758
"\177\377\377\377\377\377\377\377" # Uses: 4706
"\001\000\000\000\000\000\001\360" # Uses: 4772
"\377\377\000\334" # Uses: 4684
"\017\000\000\000" # Uses: 4617
"\001\000\000\000\000\000\000\002" # Uses: 4528
"U\035\007" # Uses: 4534
"\377\377\377\376" # Uses: 4643
"\377\377\377\364" # Uses: 4290
"1\0350\033\006\003U\004\003\014\024test interme!iate ca" # Uses: 4088
"U\034\017" # Uses: 4065
"\034\000\000\000\000\000\000\000" # Uses: 4002
"U\035\013" # Uses: 3652
"4\001\000\000" # Uses: 3570
"\377\377\377\377\377\377\377y" # Uses: 3558
"\001\000\000\000\000\000\000\364" # Uses: 2396
"\000\000\000\240" # Uses: 2377
"\000\000\000\030" # Uses: 2330
"\377\000\000\000\000\000\000\000" # Uses: 2208
"\001\000\000\023" # Uses: 1268
"\001\000\000\000\000\000\000\001" # Uses: 1019
"\000\000\000\360" # Uses: 877
"\010\000" # Uses: 811
"\004\000\000\200" # Uses: 559
###### End of recommended dictionary. ######
Done 10969236 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.9fTZETjLoH corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.CIGgib7ASP corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\032\000" # Uses: 8601
"\000\014" # Uses: 8587
"\002\000\000\000\000\000\000\000" # Uses: 8379
"\366\377\377\377" # Uses: 8442
"\000\000\000\000\000\000\000\317" # Uses: 8495
"\000\013" # Uses: 8347
"\015\000" # Uses: 8363
"\376\377\377\357" # Uses: 8014
"\001\000\000\001" # Uses: 8043
"[\342\217\317~1\272d\373$Y\342x\357\003.:\011\266\030Q\225-n\205\367F\025\017\312\337\361" # Uses: 8067
"T\000" # Uses: 8074
"\377\006" # Uses: 7835
"sl\015\254u*\000\000" # Uses: 7862
"DeltaFr" # Uses: 7857
"\001\000\000\000\000\000\000&" # Uses: 7741
"\032\001\000\000\000\000\000\000" # Uses: 7758
"\322\000\000\000\000\000\000\000" # Uses: 7661
"\3604\366B\312\035\236\210\351\357\352\374\261\\|\223z\241\236\004\260\200\362s5\341\332p\321\312\022\001" # Uses: 7575
"D&ltaFr" # Uses: 7451
"x\011\000\000\000\000\000\000" # Uses: 7498
"ContentTy" # Uses: 7371
"\001\014" # Uses: 7179
"8\032?\307\250\260\202\372(a:M\007\362\307U?N\031\030\356\007\312\251\350\267\316\336Z\234\240j" # Uses: 7185
"\377\377\377\377\377\377\377L" # Uses: 6981
"LimitedSubjects" # Uses: 6914
"\377\377\377\377~\377\377\377" # Uses: 6977
"BlockedSPK" # Uses: 6746
"\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\020\000\000" # Uses: 6550
"\377\377\377\003" # Uses: 6495
"\001\000\000\020" # Uses: 6252
"\016\000\000\000" # Uses: 6330
"\000\010" # Uses: 6185
"\320\001\000\000\000\000\000\000" # Uses: 6130
"DeltaFro" # Uses: 6083
"\024\000" # Uses: 6011
"\377\377\377\377\377\377\377\024" # Uses: 5755
"\011\000" # Uses: 5757
"U\000\000\000" # Uses: 5093
"\377\377\377\002" # Uses: 5052
"\377\377\377\377\377\377\377\034" # Uses: 4919
"\025\000" # Uses: 4696
"\377\377\377\363" # Uses: 4591
"\013\000" # Uses: 4544
"\000\000\000\014" # Uses: 4482
"\000\000\000\000\000\000V\"" # Uses: 4405
"\014\000\000\000" # Uses: 4419
"\001\000\000\000\000\000\000\003" # Uses: 4028
"\000\000\000\005" # Uses: 4029
"\000\000\000\000\012\217qD" # Uses: 3974
"\324\000\000\000\000\000\000\000" # Uses: 3993
"Seq\\\\\342\271\236n" # Uses: 3914
"\000\000\000\000\000\000\000\020" # Uses: 3821
"\000\000\000\000\000\000\000\376" # Uses: 3565
"Limit" # Uses: 3588
"\001\000\000\006" # Uses: 3436
"\330\000\000\000\000\000\000\000" # Uses: 3415
"\377\377\377\377\377\377\377\020" # Uses: 3424
"m\000" # Uses: 3431
"\313\314\314\014" # Uses: 3415
"\005\000" # Uses: 3343
"\242\000" # Uses: 3031
"\027\000" # Uses: 3137
"\000\000P\303\214#\310\010" # Uses: 2984
"/\000\000\000\000\000\000\000" # Uses: 3027
"SGGGGGGGGGG" # Uses: 2938
"\000\000\000\000\000\000\000\005" # Uses: 2351
"\001\000\000\031" # Uses: 2355
"NumPaqen" # Uses: 2448
"\000\000\000\207" # Uses: 2283
"\303\000\000\000\000\000\000\000" # Uses: 2311
"\001\000\001\000" # Uses: 2178
"\001\000*u\254\023\234/" # Uses: 1907
"\361\377\377\377" # Uses: 1637
"CoptentT" # Uses: 775
"\000\000\000\370" # Uses: 481
"\001\000\000\000\000\000\000\001" # Uses: 147
"\001\000\000\000\012\220+\014" # Uses: 48
"\001\000\000\000\000\000\000\231" # Uses: 49
###### End of recommended dictionary. ######
Done 22743892 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.CIGgib7ASP corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.kZJbJzAHNf corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000?" # Uses: 3863
"0\000\000\000\000\000\000\000" # Uses: 3936
"\375\377\000\000" # Uses: 3844
"\035\000\000\000\000\000\000\000" # Uses: 3721
"\001\000\000\000\000\000\000\033" # Uses: 3855
"\000\000" # Uses: 3893
"\377\377\377\027" # Uses: 3818
"\001\000\375\360" # Uses: 3771
"\377\377\377\377\377\377\377\024" # Uses: 3635
"\377\3777=" # Uses: 3588
"\377\377\377\177" # Uses: 3572
"\000\000\000\000\000\000\000$" # Uses: 3483
"\001\000\000\007" # Uses: 3535
"\357\373" # Uses: 3564
"\317\375" # Uses: 3502
"\000\000\000\000\000\000\000," # Uses: 3537
"\025\000\000\000\000\000\000\000" # Uses: 3395
"\200\000" # Uses: 3448
"\006\000\000\000\000\000\000\000" # Uses: 3268
"\321\375" # Uses: 3303
"\376\377" # Uses: 3327
"\012\000\000\200" # Uses: 3219
"\000\000\000\200" # Uses: 3100
"\001\000\000\000\000\000\000`" # Uses: 3000
";0\000\000" # Uses: 3007
",\000\000\000\000\000\000\000" # Uses: 2902
"\001\000\000\000\000\000\000\020" # Uses: 2740
"\377\377\377q" # Uses: 2854
"\012\000\000@" # Uses: 2851
"1\261" # Uses: 2857
"!\000\000\000" # Uses: 2830
"\201\000" # Uses: 3026
"\377\377\377\377\377\377\377/" # Uses: 2844
"\000\200" # Uses: 2907
"\000\000\000\027" # Uses: 2741
"\377\377\377\377\377\377\377(" # Uses: 2671
"_\000\000\000\000\000\000\000" # Uses: 2674
"\317\375\000\000" # Uses: 2703
"\001\024" # Uses: 2767
"\001\002" # Uses: 2724
"\000\00009" # Uses: 2517
"(\000\000\000" # Uses: 2605
"5\000\000\000\000\000\000\000" # Uses: 2555
"\000\000\000\000\000\000\000\031" # Uses: 2415
"\377\377\377\377\377\377\377\013" # Uses: 2416
"\000\000\000\000\000\000\0001" # Uses: 2335
"\016\000\000\000\000\000\000\000" # Uses: 2298
"\000\00000" # Uses: 2267
"\000\000\000\000\000\000\000\004" # Uses: 2251
"\001\000\000\000\000\000\000\006" # Uses: 2042
"*\006\000\000" # Uses: 1982
"\000\000\000\020" # Uses: 1987
"\033$\000\000" # Uses: 1846
"\014\027\000\000" # Uses: 1918
"\200\000\000\000" # Uses: 1908
"\000\0000=" # Uses: 1815
"\000\000\000\000\000\000\000\000" # Uses: 1556
"\017\000\000\000" # Uses: 1575
"\377\377\000\000" # Uses: 1534
"\377\377\377\377\377\377\377\007" # Uses: 1555
"v\000\000\000\000\000\000\000" # Uses: 1482
"o\000\000\000\000\000\000\000" # Uses: 1538
"\000\000\000\000\000\000\000\027" # Uses: 1427
"\375\320" # Uses: 1447
"\377\377\377\377\377\377\377\023" # Uses: 1275
"\031\000\000\000\000\000\000\000" # Uses: 1239
"\320\375" # Uses: 1108
"$\000\000\000\000\000\000\000" # Uses: 1022
"\001\000\000\000\000\000\000\003" # Uses: 671
"+\000\000\000\000\000\000\000" # Uses: 638
"\000\000\000\000\000\000\000\026" # Uses: 635
"\001\000\000\000\000\000\000-" # Uses: 553
"\001\000\000\000\000\000\000@" # Uses: 205
"\377\37732" # Uses: 172
"\033\000\000\000\000\000\000\000" # Uses: 115
"\000\000\000\000\000\000\001v" # Uses: 120
"\001\000\000\000\000\000\000\015" # Uses: 62
"\001\000\000\000\000\000\000A" # Uses: 16
###### End of recommended dictionary. ######
Done 5725804 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.kZJbJzAHNf corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.F6hynvNLKn corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 68
```
#2003780	REDUCE cov: 2117 ft: 13611 corp: 3257/415Kb lim: 621 exec/s: 29907 rss: 43Mb L: 196/583 MS: 1 EraseBytes-
#2003886	REDUCE cov: 2117 ft: 13615 corp: 3258/415Kb lim: 621 exec/s: 29908 rss: 43Mb L: 491/583 MS: 1 CopyPart-
#2004337	REDUCE cov: 2117 ft: 13615 corp: 3258/415Kb lim: 621 exec/s: 29915 rss: 43Mb L: 22/583 MS: 1 EraseBytes-
#2004393	NEW    cov: 2117 ft: 13616 corp: 3259/416Kb lim: 621 exec/s: 29916 rss: 43Mb L: 523/583 MS: 1 CopyPart-
#2004460	REDUCE cov: 2117 ft: 13616 corp: 3259/416Kb lim: 621 exec/s: 29917 rss: 43Mb L: 26/583 MS: 2 InsertByte-EraseBytes-
#2004516	REDUCE cov: 2117 ft: 13616 corp: 3259/416Kb lim: 621 exec/s: 29918 rss: 43Mb L: 44/583 MS: 1 EraseBytes-
#2004828	REDUCE cov: 2117 ft: 13617 corp: 3260/416Kb lim: 621 exec/s: 29922 rss: 43Mb L: 534/583 MS: 2 ChangeASCIIInt-CopyPart-
#2005020	REDUCE cov: 2117 ft: 13617 corp: 3260/416Kb lim: 621 exec/s: 29925 rss: 43Mb L: 50/583 MS: 2 EraseBytes-CMP- DE: "\001\000\000p"-
#2005076	REDUCE cov: 2117 ft: 13617 corp: 3260/416Kb lim: 621 exec/s: 29926 rss: 43Mb L: 165/583 MS: 1 EraseBytes-
#2005307	REDUCE cov: 2117 ft: 13617 corp: 3260/416Kb lim: 621 exec/s: 29929 rss: 43Mb L: 215/583 MS: 1 EraseBytes-
#2005319	REDUCE cov: 2117 ft: 13617 corp: 3260/416Kb lim: 621 exec/s: 29930 rss: 43Mb L: 136/583 MS: 2 CopyPart-EraseBytes-
#2006016	REDUCE cov: 2117 ft: 13617 corp: 3260/416Kb lim: 621 exec/s: 29940 rss: 43Mb L: 479/583 MS: 2 ChangeBit-EraseBytes-
#2006073	REDUCE cov: 2117 ft: 13617 corp: 3260/416Kb lim: 621 exec/s: 29941 rss: 43Mb L: 59/583 MS: 2 ChangeByte-EraseBytes-
#2006165	NEW    cov: 2117 ft: 13618 corp: 3261/417Kb lim: 621 exec/s: 29942 rss: 43Mb L: 510/583 MS: 2 ShuffleBytes-CrossOver-
#2006352	NEW    cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29945 rss: 43Mb L: 422/583 MS: 2 PersAutoDict-ChangeBit- DE: "sf"-
#2006366	REDUCE cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29945 rss: 43Mb L: 113/583 MS: 4 PersAutoDict-CopyPart-CopyPart-EraseBytes- DE: "\365\000\000\000\000\000\000\000"-
#2006648	REDUCE cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29949 rss: 43Mb L: 294/583 MS: 2 ChangeBinInt-EraseBytes-
#2007205	REDUCE cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29958 rss: 43Mb L: 363/583 MS: 2 CopyPart-EraseBytes-
#2007211	REDUCE cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29958 rss: 43Mb L: 66/583 MS: 1 EraseBytes-
#2007430	REDUCE cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29961 rss: 43Mb L: 60/583 MS: 4 ChangeASCIIInt-ChangeBit-CopyPart-EraseBytes-
#2007566	REDUCE cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29963 rss: 43Mb L: 205/583 MS: 1 EraseBytes-
#2007617	REDUCE cov: 2117 ft: 13619 corp: 3262/417Kb lim: 621 exec/s: 29964 rss: 43Mb L: 27/583 MS: 1 EraseBytes-
#2008149	REDUCE cov: 2117 ft: 13621 corp: 3263/417Kb lim: 621 exec/s: 29972 rss: 43Mb L: 457/583 MS: 2 InsertRepeatedBytes-CrossOver-
#2008205	REDUCE cov: 2117 ft: 13621 corp: 3263/417Kb lim: 621 exec/s: 29973 rss: 43Mb L: 66/583 MS: 1 EraseBytes-
#2008302	REDUCE cov: 2117 ft: 13621 corp: 3263/417Kb lim: 621 exec/s: 29974 rss: 43Mb L: 141/583 MS: 2 InsertByte-EraseBytes-
#2008673	REDUCE cov: 2117 ft: 13621 corp: 3263/417Kb lim: 621 exec/s: 29980 rss: 43Mb L: 98/583 MS: 1 EraseBytes-
#2008799	NEW    cov: 2117 ft: 13622 corp: 3264/418Kb lim: 621 exec/s: 29982 rss: 43Mb L: 471/583 MS: 1 CopyPart-
#2008904	REDUCE cov: 2117 ft: 13622 corp: 3264/418Kb lim: 621 exec/s: 29983 rss: 43Mb L: 32/583 MS: 5 ChangeASCIIInt-ChangeByte-EraseBytes-ShuffleBytes-ShuffleBytes-
#2009032	NEW    cov: 2117 ft: 13626 corp: 3265/418Kb lim: 621 exec/s: 29985 rss: 43Mb L: 539/583 MS: 3 ChangeASCIIInt-ChangeByte-CrossOver-
#2009222	NEW    cov: 2117 ft: 13627 corp: 3266/419Kb lim: 621 exec/s: 29988 rss: 43Mb L: 614/614 MS: 5 ShuffleBytes-ShuffleBytes-InsertRepeatedBytes-CMP-CopyPart- DE: "\000\000\000\000\000\000\002\000"-
#2009352	REDUCE cov: 2117 ft: 13627 corp: 3266/419Kb lim: 621 exec/s: 29990 rss: 43Mb L: 71/614 MS: 5 ChangeByte-ChangeByte-CopyPart-ChangeBinInt-EraseBytes-
#2009908	REDUCE cov: 2117 ft: 13627 corp: 3266/419Kb lim: 621 exec/s: 29557 rss: 43Mb L: 520/614 MS: 1 EraseBytes-
#2010221	REDUCE cov: 2117 ft: 13627 corp: 3266/419Kb lim: 621 exec/s: 29562 rss: 43Mb L: 61/614 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#2010267	REDUCE cov: 2117 ft: 13627 corp: 3266/419Kb lim: 621 exec/s: 29562 rss: 43Mb L: 156/614 MS: 1 EraseBytes-
#2010273	REDUCE cov: 2117 ft: 13627 corp: 3266/419Kb lim: 621 exec/s: 29562 rss: 43Mb L: 20/614 MS: 1 EraseBytes-
#2011040	NEW    cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29574 rss: 43Mb L: 383/614 MS: 2 ChangeBit-InsertByte-
#2011124	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29575 rss: 43Mb L: 118/614 MS: 4 ChangeByte-EraseBytes-ChangeASCIIInt-EraseBytes-
#2011300	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29577 rss: 43Mb L: 132/614 MS: 1 EraseBytes-
#2011376	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29579 rss: 43Mb L: 173/614 MS: 1 EraseBytes-
#2011524	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29581 rss: 43Mb L: 18/614 MS: 3 InsertByte-EraseBytes-EraseBytes-
#2012000	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29588 rss: 43Mb L: 64/614 MS: 1 EraseBytes-
#2012237	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29591 rss: 43Mb L: 30/614 MS: 2 InsertByte-EraseBytes-
#2012668	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29598 rss: 43Mb L: 6/614 MS: 1 EraseBytes-
#2012739	REDUCE cov: 2117 ft: 13628 corp: 3267/419Kb lim: 621 exec/s: 29599 rss: 43Mb L: 11/614 MS: 1 EraseBytes-
#2012925	REDUCE cov: 2121 ft: 13632 corp: 3268/419Kb lim: 621 exec/s: 29601 rss: 43Mb L: 84/614 MS: 1 CopyPart-
#2013127	REDUCE cov: 2121 ft: 13632 corp: 3268/419Kb lim: 621 exec/s: 29604 rss: 43Mb L: 63/614 MS: 2 ShuffleBytes-EraseBytes-
#2013166	REDUCE cov: 2121 ft: 13632 corp: 3268/419Kb lim: 621 exec/s: 29605 rss: 43Mb L: 153/614 MS: 4 ChangeASCIIInt-CopyPart-ChangeBinInt-EraseBytes-
#2013437	REDUCE cov: 2121 ft: 13632 corp: 3268/419Kb lim: 621 exec/s: 29609 rss: 43Mb L: 65/614 MS: 1 EraseBytes-

thread '<unnamed>' (5245) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5245== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 3 InsertRepeatedBytes-ChangeBit-InsertRepeatedBytes-; base unit: 1360941fa004f4ef75fa5125f41aa8e833f7f74d
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-619b25da036d950f616326c250ceff18b58b7755

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-619b25da036d950f616326c250ceff18b58b7755

Output of `std::fmt::Debug`:

	[103, 105, 98, 98, 115, 104, 10, 56, 32, 97, 170, 98, 46, 32, 46, 99, 32, 52, 97, 97, 109, 112, 44, 195, 179, 46, 116, 109, 97, 109, 112, 44, 49, 53, 46, 116, 109, 115, 116, 59, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 120, 46, 98, 97, 46, 120, 110, 45, 45, 100, 97, 109, 46, 120, 99, 40, 91, 54, 108, 104, 111, 115, 116, 98, 97, 46, 120, 110, 45, 45, 32, 126, 97, 46, 98, 45, 100, 52, 97, 109, 115, 116, 59, 56, 4, 0, 97, 46, 120, 110, 45, 45, 100, 52, 126, 43, 0, 97, 109, 112, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 87, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 18, 18, 18, 18, 18, 18, 18, 18, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 81, 81, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 199, 179, 44, 199, 179, 0, 12, 45, 100, 52, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 120, 46, 98, 97, 46, 97, 109, 46, 120, 99, 40, 91, 58, 58, 49, 93]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-619b25da036d950f616326c250ceff18b58b7755

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-619b25da036d950f616326c250ceff18b58b7755

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.F6hynvNLKn corpus/dns_hosts_parse`
```
reasons:
```
17417-#2013166	REDUCE cov: 2121 ft: 13632 corp: 3268/419Kb lim: 621 exec/s: 29605 rss: 43Mb L: 153/614 MS: 4 ChangeASCIIInt-CopyPart-ChangeBinInt-EraseBytes-
17418-#2013437	REDUCE cov: 2121 ft: 13632 corp: 3268/419Kb lim: 621 exec/s: 29609 rss: 43Mb L: 65/614 MS: 1 EraseBytes-
17419-
17420:thread '<unnamed>' (5245) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
17421-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
17422-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
17423-==5245== ERROR: libFuzzer: deadly signal
17424-NOTE: libFuzzer has rudimentary signal handlers.
17425-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
17426-SUMMARY: libFuzzer: deadly signal
17427-MS: 3 InsertRepeatedBytes-ChangeBit-InsertRepeatedBytes-; base unit: 1360941fa004f4ef75fa5125f41aa8e833f7f74d
17428-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-619b25da036d950f616326c250ceff18b58b7755
17429-
17430-────────────────────────────────────────────────────────────────────────────────
17431-
17432-Failing input:
17433-
17434-	artifacts/dns_hosts_parse/crash-619b25da036d950f616326c250ceff18b58b7755
17435-
17436-Output of `std::fmt::Debug`:
17437-
17438-	[103, 105, 98, 98, 115, 104, 10, 56, 32, 97, 170, 98, 46, 32, 46, 99, 32, 52, 97, 97, 109, 112, 44, 195, 179, 46, 116, 109, 97, 109, 112, 44, 49, 53, 46, 116, 109, 115, 116, 59, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 120, 46, 98, 97, 46, 120, 110, 45, 45, 100, 97, 109, 46, 120, 99, 40, 91, 54, 108, 104, 111, 115, 116, 98, 97, 46, 120, 110, 45, 45, 32, 126, 97, 46, 98, 45, 100, 52, 97, 109, 115, 116, 59, 56, 4, 0, 97, 46, 120, 110, 45, 45, 100, 52, 126, 43, 0, 97, 109, 112, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 87, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 18, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 18, 18, 18, 18, 18, 18, 18, 18, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 81, 81, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 199, 179, 44, 199, 179, 0, 12, 45, 100, 52, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 120, 46, 98, 97, 46, 97, 109, 46, 120, 99, 40, 91, 58, 58, 49, 93]
17439-
17440-Reproduce with:
17441-
17442-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-619b25da036d950f616326c250ceff18b58b7755
17443-
17444-Minimize test case with:
17445-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.tU6lMqElKd corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 122
```
#3314	REDUCE cov: 44 ft: 55 corp: 20/344b lim: 45 exec/s: 0 rss: 42Mb L: 34/35 MS: 2 InsertRepeatedBytes-EraseBytes-
#3500	REDUCE cov: 44 ft: 55 corp: 20/341b lim: 45 exec/s: 0 rss: 42Mb L: 32/34 MS: 1 EraseBytes-
#3552	REDUCE cov: 44 ft: 55 corp: 20/329b lim: 45 exec/s: 0 rss: 42Mb L: 20/34 MS: 2 ChangeBinInt-EraseBytes-
#4018	REDUCE cov: 44 ft: 55 corp: 20/324b lim: 45 exec/s: 0 rss: 42Mb L: 15/34 MS: 1 EraseBytes-
#4380	REDUCE cov: 44 ft: 55 corp: 20/314b lim: 45 exec/s: 0 rss: 42Mb L: 14/34 MS: 2 InsertByte-EraseBytes-
#4506	REDUCE cov: 44 ft: 55 corp: 20/312b lim: 45 exec/s: 0 rss: 42Mb L: 30/34 MS: 1 EraseBytes-
#4726	REDUCE cov: 44 ft: 55 corp: 20/311b lim: 45 exec/s: 0 rss: 42Mb L: 15/34 MS: 5 InsertRepeatedBytes-CrossOver-ShuffleBytes-EraseBytes-CrossOver-
#4834	REDUCE cov: 44 ft: 55 corp: 20/310b lim: 45 exec/s: 0 rss: 42Mb L: 14/34 MS: 3 EraseBytes-ChangeBit-CopyPart-
#5226	REDUCE cov: 44 ft: 55 corp: 20/306b lim: 45 exec/s: 0 rss: 42Mb L: 20/34 MS: 2 ChangeBinInt-EraseBytes-
#5277	REDUCE cov: 44 ft: 58 corp: 21/343b lim: 45 exec/s: 0 rss: 42Mb L: 37/37 MS: 1 InsertRepeatedBytes-
#5477	REDUCE cov: 44 ft: 58 corp: 21/342b lim: 45 exec/s: 0 rss: 42Mb L: 13/37 MS: 5 CopyPart-ChangeBinInt-ChangeBit-CopyPart-CrossOver-
#6674	REDUCE cov: 44 ft: 58 corp: 21/332b lim: 55 exec/s: 0 rss: 42Mb L: 24/37 MS: 2 ShuffleBytes-EraseBytes-
#9010	REDUCE cov: 44 ft: 61 corp: 22/388b lim: 77 exec/s: 0 rss: 42Mb L: 56/56 MS: 1 InsertRepeatedBytes-
#9471	REDUCE cov: 44 ft: 61 corp: 22/385b lim: 77 exec/s: 0 rss: 42Mb L: 53/53 MS: 1 EraseBytes-
#10891	REDUCE cov: 44 ft: 61 corp: 22/382b lim: 89 exec/s: 0 rss: 42Mb L: 50/50 MS: 5 InsertByte-CopyPart-ChangeBit-CMP-EraseBytes- DE: "\001\000\000\000"-
#14259	REDUCE cov: 44 ft: 61 corp: 22/379b lim: 119 exec/s: 0 rss: 42Mb L: 17/50 MS: 3 ChangeByte-InsertByte-EraseBytes-
#15520	REDUCE cov: 44 ft: 61 corp: 22/375b lim: 131 exec/s: 0 rss: 42Mb L: 46/46 MS: 1 EraseBytes-
#15957	REDUCE cov: 44 ft: 61 corp: 22/374b lim: 131 exec/s: 0 rss: 42Mb L: 31/46 MS: 2 EraseBytes-CrossOver-
#16499	REDUCE cov: 44 ft: 61 corp: 22/368b lim: 131 exec/s: 0 rss: 42Mb L: 25/46 MS: 2 CopyPart-EraseBytes-
#17360	REDUCE cov: 44 ft: 61 corp: 22/366b lim: 138 exec/s: 0 rss: 42Mb L: 22/46 MS: 1 EraseBytes-
#18479	REDUCE cov: 44 ft: 61 corp: 22/362b lim: 145 exec/s: 0 rss: 42Mb L: 21/46 MS: 4 CopyPart-ShuffleBytes-ChangeBit-EraseBytes-
#19186	REDUCE cov: 44 ft: 61 corp: 22/361b lim: 152 exec/s: 0 rss: 42Mb L: 13/46 MS: 2 ChangeByte-EraseBytes-
#26844	REDUCE cov: 44 ft: 64 corp: 23/514b lim: 222 exec/s: 0 rss: 42Mb L: 153/153 MS: 3 ChangeByte-ChangeBinInt-InsertRepeatedBytes-
#27154	REDUCE cov: 44 ft: 64 corp: 23/513b lim: 222 exec/s: 0 rss: 42Mb L: 36/153 MS: 5 ChangeBinInt-EraseBytes-ChangeByte-ShuffleBytes-CrossOver-
#29226	REDUCE cov: 44 ft: 64 corp: 23/503b lim: 236 exec/s: 0 rss: 42Mb L: 143/143 MS: 2 ChangeBit-EraseBytes-
#30572	REDUCE cov: 44 ft: 64 corp: 23/501b lim: 243 exec/s: 0 rss: 42Mb L: 141/141 MS: 1 EraseBytes-
#34466	REDUCE cov: 44 ft: 64 corp: 23/479b lim: 281 exec/s: 0 rss: 42Mb L: 119/119 MS: 4 CrossOver-ChangeBit-ChangeBit-CopyPart-
#37432	REDUCE cov: 44 ft: 64 corp: 23/474b lim: 305 exec/s: 0 rss: 42Mb L: 114/114 MS: 1 EraseBytes-
#38618	REDUCE cov: 44 ft: 64 corp: 23/473b lim: 313 exec/s: 0 rss: 42Mb L: 45/114 MS: 1 EraseBytes-
#39925	REDUCE cov: 44 ft: 64 corp: 23/470b lim: 321 exec/s: 0 rss: 42Mb L: 111/111 MS: 2 EraseBytes-CopyPart-
#44431	REDUCE cov: 44 ft: 64 corp: 23/468b lim: 361 exec/s: 0 rss: 42Mb L: 20/111 MS: 1 EraseBytes-
#54641	REDUCE cov: 44 ft: 64 corp: 23/467b lim: 457 exec/s: 0 rss: 42Mb L: 19/111 MS: 5 ChangeBit-ChangeBit-ShuffleBytes-ShuffleBytes-EraseBytes-
#57077	REDUCE cov: 44 ft: 64 corp: 23/466b lim: 481 exec/s: 0 rss: 42Mb L: 110/110 MS: 1 EraseBytes-
#68723	REDUCE cov: 44 ft: 64 corp: 23/465b lim: 594 exec/s: 0 rss: 42Mb L: 13/110 MS: 1 EraseBytes-
#127399	REDUCE cov: 44 ft: 64 corp: 23/464b lim: 1176 exec/s: 0 rss: 42Mb L: 109/109 MS: 1 EraseBytes-
#237803	REDUCE cov: 44 ft: 64 corp: 23/456b lim: 2265 exec/s: 0 rss: 42Mb L: 101/101 MS: 4 ShuffleBytes-CrossOver-InsertByte-EraseBytes-
#242018	REDUCE cov: 44 ft: 64 corp: 23/453b lim: 2298 exec/s: 0 rss: 42Mb L: 98/98 MS: 5 ChangeBinInt-ShuffleBytes-CMP-ChangeByte-EraseBytes- DE: "\001\000"-
#242314	REDUCE cov: 44 ft: 64 corp: 23/452b lim: 2298 exec/s: 0 rss: 42Mb L: 97/97 MS: 1 EraseBytes-
#266919	REDUCE cov: 44 ft: 64 corp: 23/451b lim: 2540 exec/s: 0 rss: 42Mb L: 35/97 MS: 5 ShuffleBytes-ChangeBinInt-CrossOver-ChangeBinInt-EraseBytes-
#273130	REDUCE cov: 44 ft: 64 corp: 23/450b lim: 2595 exec/s: 0 rss: 42Mb L: 34/97 MS: 1 EraseBytes-
#308239	REDUCE cov: 44 ft: 64 corp: 23/445b lim: 2936 exec/s: 0 rss: 42Mb L: 25/97 MS: 4 CrossOver-ChangeByte-ChangeBit-EraseBytes-
#313951	REDUCE cov: 44 ft: 64 corp: 23/442b lim: 2991 exec/s: 0 rss: 42Mb L: 22/97 MS: 2 ChangeBit-EraseBytes-
#333021	REDUCE cov: 44 ft: 64 corp: 23/441b lim: 3178 exec/s: 0 rss: 42Mb L: 21/97 MS: 5 CopyPart-CMP-CopyPart-ChangeBit-EraseBytes- DE: "\000\000"-
#367471	REDUCE cov: 44 ft: 64 corp: 23/440b lim: 3519 exec/s: 0 rss: 42Mb L: 20/97 MS: 5 ShuffleBytes-ChangeBit-ChangeByte-ChangeBinInt-EraseBytes-
#376551	REDUCE cov: 44 ft: 64 corp: 23/438b lim: 3607 exec/s: 0 rss: 42Mb L: 14/97 MS: 5 PersAutoDict-EraseBytes-InsertByte-CrossOver-InsertByte- DE: "\000\000\000\000"-
#380934	REDUCE cov: 44 ft: 64 corp: 23/437b lim: 3640 exec/s: 0 rss: 42Mb L: 16/97 MS: 3 InsertByte-EraseBytes-CMP- DE: "\001\000"-
#389718	REDUCE cov: 44 ft: 64 corp: 23/436b lim: 3717 exec/s: 0 rss: 42Mb L: 15/97 MS: 4 ChangeBit-CrossOver-ChangeBinInt-EraseBytes-
#390889	REDUCE cov: 44 ft: 64 corp: 23/435b lim: 3728 exec/s: 0 rss: 42Mb L: 19/97 MS: 1 EraseBytes-
#409171	REDUCE cov: 44 ft: 64 corp: 23/433b lim: 3904 exec/s: 0 rss: 42Mb L: 17/97 MS: 2 CrossOver-EraseBytes-
#470779	REDUCE cov: 44 ft: 64 corp: 23/431b lim: 4096 exec/s: 0 rss: 42Mb L: 95/95 MS: 3 CopyPart-ShuffleBytes-EraseBytes-
#482460	REDUCE cov: 44 ft: 64 corp: 23/429b lim: 4096 exec/s: 0 rss: 42Mb L: 93/93 MS: 1 EraseBytes-
#512400	REDUCE cov: 44 ft: 64 corp: 23/426b lim: 4096 exec/s: 0 rss: 42Mb L: 90/90 MS: 5 ChangeBinInt-EraseBytes-ShuffleBytes-CopyPart-EraseBytes-
#516876	REDUCE cov: 44 ft: 64 corp: 23/424b lim: 4096 exec/s: 0 rss: 42Mb L: 88/88 MS: 1 EraseBytes-
#523378	REDUCE cov: 44 ft: 64 corp: 23/422b lim: 4096 exec/s: 0 rss: 42Mb L: 86/86 MS: 2 ShuffleBytes-EraseBytes-
#741714	REDUCE cov: 44 ft: 64 corp: 23/421b lim: 4096 exec/s: 0 rss: 42Mb L: 85/85 MS: 1 EraseBytes-
#755891	REDUCE cov: 44 ft: 64 corp: 23/420b lim: 4096 exec/s: 0 rss: 42Mb L: 84/84 MS: 2 CrossOver-EraseBytes-
#761963	REDUCE cov: 44 ft: 64 corp: 23/419b lim: 4096 exec/s: 0 rss: 42Mb L: 83/83 MS: 2 CopyPart-EraseBytes-
#819471	REDUCE cov: 44 ft: 64 corp: 23/418b lim: 4096 exec/s: 0 rss: 42Mb L: 82/82 MS: 3 EraseBytes-CMP-CopyPart- DE: "\377\377"-
#925870	REDUCE cov: 44 ft: 64 corp: 23/416b lim: 4096 exec/s: 0 rss: 42Mb L: 80/80 MS: 4 CopyPart-PersAutoDict-EraseBytes-EraseBytes- DE: "\377\377"-
#958987	REDUCE cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 0 rss: 42Mb L: 78/78 MS: 2 ShuffleBytes-EraseBytes-
#1421216	REDUCE cov: 44 ft: 64 corp: 23/410b lim: 4096 exec/s: 0 rss: 42Mb L: 30/78 MS: 4 CrossOver-EraseBytes-ChangeASCIIInt-EraseBytes-
#1437809	REDUCE cov: 44 ft: 64 corp: 23/400b lim: 4096 exec/s: 0 rss: 42Mb L: 23/78 MS: 3 CrossOver-EraseBytes-EraseBytes-
#1644266	REDUCE cov: 44 ft: 64 corp: 23/399b lim: 4096 exec/s: 0 rss: 42Mb L: 77/77 MS: 2 ShuffleBytes-EraseBytes-
#1910009	REDUCE cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 0 rss: 42Mb L: 29/77 MS: 3 EraseBytes-CrossOver-CMP- DE: "\001\000"-
#4194304	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 2097152 rss: 42Mb
#8388608	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 2097152 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 2097152 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1973790 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1973790 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1973790 rss: 42Mb
#235981754	DONE   cov: 44 ft: 64 corp: 23/398b lim: 4096 exec/s: 1950262 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 3676140
"\"\000\000\000\000\000\000\000" # Uses: 3517482
"\000\000\000\000" # Uses: 3620242
"\001\000\000\000" # Uses: 3620837
"\001\000" # Uses: 3668649
"\377\377" # Uses: 3660684
###### End of recommended dictionary. ######
Done 235981754 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.tU6lMqElKd corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.LWGDgmAXFx corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#27315813	REDUCE cov: 247 ft: 678 corp: 120/9226b lim: 4096 exec/s: 354750 rss: 42Mb L: 144/678 MS: 1 EraseBytes-
#27566816	REDUCE cov: 247 ft: 678 corp: 120/9209b lim: 4096 exec/s: 353420 rss: 42Mb L: 101/678 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\003m\000\000\001\000\001\000\000\000\000\000\001"-
#27776308	REDUCE cov: 247 ft: 678 corp: 120/9207b lim: 4096 exec/s: 351598 rss: 42Mb L: 142/678 MS: 2 ChangeBinInt-EraseBytes-
#27960916	REDUCE cov: 247 ft: 678 corp: 120/9205b lim: 4096 exec/s: 353935 rss: 42Mb L: 22/678 MS: 3 ChangeByte-EraseBytes-ChangeBit-
#29706017	REDUCE cov: 247 ft: 678 corp: 120/9200b lim: 4096 exec/s: 353643 rss: 42Mb L: 107/678 MS: 1 EraseBytes-
#30397376	REDUCE cov: 247 ft: 678 corp: 120/9196b lim: 4096 exec/s: 353457 rss: 42Mb L: 93/678 MS: 4 EraseBytes-ShuffleBytes-ChangeBit-PersAutoDict- DE: "\000\201\200\000\001"-
#31569674	REDUCE cov: 247 ft: 678 corp: 120/9195b lim: 4096 exec/s: 350774 rss: 42Mb L: 14/678 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#32175931	REDUCE cov: 247 ft: 678 corp: 120/9194b lim: 4096 exec/s: 353581 rss: 42Mb L: 83/678 MS: 2 EraseBytes-CopyPart-
#32319534	REDUCE cov: 247 ft: 678 corp: 120/9193b lim: 4096 exec/s: 351299 rss: 42Mb L: 19/678 MS: 3 CrossOver-ChangeBinInt-EraseBytes-
#32761338	REDUCE cov: 247 ft: 678 corp: 120/9183b lim: 4096 exec/s: 352272 rss: 42Mb L: 52/678 MS: 4 EraseBytes-ChangeByte-CopyPart-PersAutoDict- DE: "\277\000\000\000"-
#33287964	REDUCE cov: 247 ft: 678 corp: 120/9181b lim: 4096 exec/s: 350399 rss: 42Mb L: 17/678 MS: 1 EraseBytes-
#33554432	pulse  cov: 247 ft: 678 corp: 120/9181b lim: 4096 exec/s: 353204 rss: 42Mb
#34618553	REDUCE cov: 247 ft: 678 corp: 120/9176b lim: 4096 exec/s: 353250 rss: 42Mb L: 58/678 MS: 4 CopyPart-ShuffleBytes-PersAutoDict-EraseBytes- DE: "\001s"-
#34669155	REDUCE cov: 247 ft: 678 corp: 120/9174b lim: 4096 exec/s: 353766 rss: 42Mb L: 676/676 MS: 2 CopyPart-EraseBytes-
#34931171	REDUCE cov: 247 ft: 678 corp: 120/9172b lim: 4096 exec/s: 352840 rss: 42Mb L: 674/674 MS: 1 EraseBytes-
#35059809	REDUCE cov: 247 ft: 681 corp: 121/11174b lim: 4096 exec/s: 350598 rss: 42Mb L: 2002/2002 MS: 3 CopyPart-PersAutoDict-CopyPart- DE: "\032\000\000\000\000\000\000\000"-
#35062584	REDUCE cov: 247 ft: 681 corp: 121/11152b lim: 4096 exec/s: 350625 rss: 42Mb L: 1980/1980 MS: 5 ChangeBinInt-ChangeBinInt-ChangeBinInt-InsertRepeatedBytes-EraseBytes-
#35069310	REDUCE cov: 247 ft: 681 corp: 121/10934b lim: 4096 exec/s: 350693 rss: 42Mb L: 1762/1762 MS: 1 EraseBytes-
#35088128	REDUCE cov: 247 ft: 681 corp: 121/10827b lim: 4096 exec/s: 350881 rss: 42Mb L: 1655/1655 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#35107005	REDUCE cov: 247 ft: 681 corp: 121/10688b lim: 4096 exec/s: 351070 rss: 42Mb L: 1516/1516 MS: 2 CrossOver-EraseBytes-
#35111787	REDUCE cov: 247 ft: 681 corp: 121/10602b lim: 4096 exec/s: 351117 rss: 42Mb L: 1430/1430 MS: 2 PersAutoDict-EraseBytes- DE: "\361\017\001\000\000\000\000\000"-
#35118358	REDUCE cov: 247 ft: 681 corp: 121/10592b lim: 4096 exec/s: 351183 rss: 42Mb L: 1420/1420 MS: 1 EraseBytes-
#35549924	REDUCE cov: 247 ft: 681 corp: 121/10589b lim: 4096 exec/s: 351979 rss: 42Mb L: 671/1420 MS: 1 EraseBytes-
#35766270	REDUCE cov: 247 ft: 681 corp: 121/10558b lim: 4096 exec/s: 350649 rss: 42Mb L: 1389/1389 MS: 1 EraseBytes-
#36041773	REDUCE cov: 247 ft: 681 corp: 121/10555b lim: 4096 exec/s: 349920 rss: 42Mb L: 668/1389 MS: 3 ChangeASCIIInt-ChangeBinInt-EraseBytes-
#36233895	REDUCE cov: 247 ft: 681 corp: 121/10549b lim: 4096 exec/s: 351785 rss: 42Mb L: 1383/1383 MS: 2 CopyPart-EraseBytes-
#36236376	REDUCE cov: 247 ft: 681 corp: 121/10494b lim: 4096 exec/s: 351809 rss: 42Mb L: 1328/1328 MS: 1 EraseBytes-
#36649161	REDUCE cov: 247 ft: 681 corp: 121/10478b lim: 4096 exec/s: 352395 rss: 42Mb L: 226/1328 MS: 5 InsertRepeatedBytes-PersAutoDict-PersAutoDict-ChangeBinInt-EraseBytes- DE: "\001\010"-">\000\000\000\000\000\000\000"-
#36654313	REDUCE cov: 247 ft: 681 corp: 121/10474b lim: 4096 exec/s: 352445 rss: 42Mb L: 222/1328 MS: 2 ShuffleBytes-EraseBytes-
#36774090	REDUCE cov: 247 ft: 681 corp: 121/10470b lim: 4096 exec/s: 350229 rss: 42Mb L: 1324/1324 MS: 2 EraseBytes-CopyPart-
#37199810	REDUCE cov: 247 ft: 681 corp: 121/10450b lim: 4096 exec/s: 350941 rss: 42Mb L: 1304/1304 MS: 5 ChangeASCIIInt-CrossOver-ChangeBit-ShuffleBytes-EraseBytes-
#37492381	REDUCE cov: 247 ft: 681 corp: 121/10449b lim: 4096 exec/s: 350396 rss: 42Mb L: 1303/1303 MS: 1 EraseBytes-
#40604949	REDUCE cov: 247 ft: 681 corp: 121/10446b lim: 4096 exec/s: 350042 rss: 42Mb L: 44/1303 MS: 3 EraseBytes-ChangeByte-CopyPart-
#41608718	REDUCE cov: 247 ft: 681 corp: 121/10441b lim: 4096 exec/s: 349653 rss: 42Mb L: 39/1303 MS: 4 CopyPart-CopyPart-CopyPart-EraseBytes-
#42199648	DONE   cov: 247 ft: 681 corp: 121/10441b lim: 4096 exec/s: 348757 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 94409
"\377\377\377\377\377\377\3778" # Uses: 93276
"3\000\000\000\000\000\000\000" # Uses: 92362
"\000\000\000\353" # Uses: 93407
"\001\000\000\000" # Uses: 92817
"3\000\000\000" # Uses: 93548
"H\000\000\000\000\000\000\000" # Uses: 93270
"\000\000\000\000\000\000\000\000" # Uses: 93545
"\003w\214w\006google\003com\000\000\001\000\001" # Uses: 91765
"U\000\000\000\000\000\000\000" # Uses: 93332
"\000\000\000\000\000\000\000\002" # Uses: 92631
"\004name\004test\000\000\034\000\001" # Uses: 92862
"\377\377\377\377\377\377\377\377" # Uses: 93139
"\003www\006google\003lom\000\000\001\000\001" # Uses: 91802
"\361\017\001\000\000\000\000\000" # Uses: 93833
"\000H" # Uses: 93140
"-\000\000\000\000\000\000\000" # Uses: 92938
"\000\201\200\000\001" # Uses: 93494
"\000\232" # Uses: 93195
"\003www\006ggogle\003com\000\000\001\000\001" # Uses: 91363
"\001\010" # Uses: 93399
"f\377\377\377" # Uses: 93021
"\003www\006google\003c" # Uses: 92877
"\000\373" # Uses: 93140
"\003www\006google\003co\232\377\377\376\000\001" # Uses: 91985
"\000\000\000\000\000\000\000@" # Uses: 92792
">\000\000\000\000\000\000\000" # Uses: 92578
"wFgoogle\003c" # Uses: 92056
"\000|" # Uses: 93136
"\006\000\000\000\000\000\000\000" # Uses: 92330
"\003www\006google\003com\000\000\001\000\001" # Uses: 90652
"\006google\003www\006ggogle\003cog\000\000\001\000\001" # Uses: 89496
"\277\000\000\000" # Uses: 91535
"\001\000\000\000\000\000\000\000" # Uses: 91411
"\301\377\377\377" # Uses: 91307
"\377\377\377\377\377\377\377\004" # Uses: 89791
"\001\000\000\017" # Uses: 88978
"\001s" # Uses: 89017
"l\000" # Uses: 89141
"\032\000\000\000\000\000\000\000" # Uses: 88370
"\003m\000\000\001\000\001\000\000\000\000\000\001" # Uses: 87229
"\376\377\377\354" # Uses: 84129
###### End of recommended dictionary. ######
Done 42199648 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.LWGDgmAXFx corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.RzKvsy0DF4 corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#1745705	NEW    cov: 101 ft: 288 corp: 60/1239b lim: 4096 exec/s: 1745705 rss: 42Mb L: 52/132 MS: 2 ChangeBinInt-CopyPart-
#1771625	REDUCE cov: 101 ft: 288 corp: 60/1233b lim: 4096 exec/s: 1771625 rss: 42Mb L: 62/132 MS: 5 ChangeBinInt-ChangeBinInt-EraseBytes-ChangeBinInt-CopyPart-
#2098786	REDUCE cov: 101 ft: 288 corp: 60/1232b lim: 4096 exec/s: 2098786 rss: 42Mb L: 61/132 MS: 1 EraseBytes-
#3392960	REDUCE cov: 101 ft: 288 corp: 60/1224b lim: 4096 exec/s: 1696480 rss: 42Mb L: 13/132 MS: 4 ChangeBinInt-CrossOver-EraseBytes-ChangeBinInt-
#3855348	REDUCE cov: 101 ft: 288 corp: 60/1222b lim: 4096 exec/s: 1285116 rss: 42Mb L: 27/132 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#4179290	REDUCE cov: 101 ft: 288 corp: 60/1221b lim: 4096 exec/s: 1393096 rss: 42Mb L: 20/132 MS: 2 ChangeBit-EraseBytes-
#4194304	pulse  cov: 101 ft: 288 corp: 60/1221b lim: 4096 exec/s: 1398101 rss: 42Mb
#8388608	pulse  cov: 101 ft: 288 corp: 60/1221b lim: 4096 exec/s: 1398101 rss: 42Mb
#8881869	REDUCE cov: 101 ft: 288 corp: 60/1220b lim: 4096 exec/s: 1268838 rss: 42Mb L: 20/132 MS: 4 ChangeBit-EraseBytes-ChangeBinInt-InsertByte-
#9444251	REDUCE cov: 101 ft: 288 corp: 60/1219b lim: 4096 exec/s: 1349178 rss: 42Mb L: 20/132 MS: 2 EraseBytes-ChangeBinInt-
#10167234	REDUCE cov: 101 ft: 288 corp: 60/1216b lim: 4096 exec/s: 1270904 rss: 42Mb L: 18/132 MS: 3 EraseBytes-ChangeBinInt-ChangeByte-
#10459126	REDUCE cov: 101 ft: 288 corp: 60/1206b lim: 4096 exec/s: 1307390 rss: 42Mb L: 8/132 MS: 2 EraseBytes-EraseBytes-
#12899346	REDUCE cov: 101 ft: 288 corp: 60/1205b lim: 4096 exec/s: 1289934 rss: 42Mb L: 3/132 MS: 5 ChangeBinInt-InsertByte-EraseBytes-ChangeBit-CrossOver-
#13228634	REDUCE cov: 101 ft: 288 corp: 60/1204b lim: 4096 exec/s: 1322863 rss: 42Mb L: 20/132 MS: 3 CopyPart-EraseBytes-ChangeBit-
#16378073	REDUCE cov: 101 ft: 288 corp: 60/1203b lim: 4096 exec/s: 1259851 rss: 42Mb L: 20/132 MS: 4 EraseBytes-ChangeByte-CMP-ChangeBit- DE: "\005\000\000\000"-
#16443565	REDUCE cov: 101 ft: 292 corp: 61/1230b lim: 4096 exec/s: 1264889 rss: 42Mb L: 27/132 MS: 2 CrossOver-CrossOver-
#16777216	pulse  cov: 101 ft: 292 corp: 61/1230b lim: 4096 exec/s: 1290555 rss: 42Mb
#18781639	REDUCE cov: 101 ft: 299 corp: 62/1355b lim: 4096 exec/s: 1252109 rss: 42Mb L: 125/132 MS: 4 ChangeBit-ChangeByte-CopyPart-CopyPart-
#18790130	REDUCE cov: 101 ft: 299 corp: 62/1337b lim: 4096 exec/s: 1252675 rss: 42Mb L: 107/132 MS: 1 EraseBytes-
#19136758	REDUCE cov: 101 ft: 299 corp: 62/1333b lim: 4096 exec/s: 1275783 rss: 42Mb L: 103/132 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#20062681	REDUCE cov: 101 ft: 299 corp: 62/1332b lim: 4096 exec/s: 1253917 rss: 42Mb L: 102/132 MS: 3 CopyPart-EraseBytes-CrossOver-
#23364144	REDUCE cov: 101 ft: 299 corp: 62/1331b lim: 4096 exec/s: 1298008 rss: 42Mb L: 51/132 MS: 3 CrossOver-EraseBytes-ChangeASCIIInt-
#26431138	REDUCE cov: 101 ft: 299 corp: 62/1322b lim: 4096 exec/s: 1258625 rss: 42Mb L: 12/132 MS: 4 EraseBytes-ChangeByte-ShuffleBytes-CrossOver-
#26485784	REDUCE cov: 101 ft: 299 corp: 62/1320b lim: 4096 exec/s: 1261227 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#26615130	REDUCE cov: 101 ft: 299 corp: 62/1318b lim: 4096 exec/s: 1267387 rss: 42Mb L: 100/132 MS: 1 EraseBytes-
#27186078	REDUCE cov: 101 ft: 299 corp: 62/1316b lim: 4096 exec/s: 1294575 rss: 42Mb L: 27/132 MS: 3 PersAutoDict-EraseBytes-ChangeBit- DE: "O\000\000\000\000\000\000\000"-
#27411414	REDUCE cov: 101 ft: 299 corp: 62/1314b lim: 4096 exec/s: 1305305 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#33554432	pulse  cov: 101 ft: 299 corp: 62/1314b lim: 4096 exec/s: 1290555 rss: 42Mb
#42453116	REDUCE cov: 101 ft: 299 corp: 62/1311b lim: 4096 exec/s: 1286458 rss: 42Mb L: 49/132 MS: 2 EraseBytes-ChangeBinInt-
#47386497	REDUCE cov: 101 ft: 299 corp: 62/1310b lim: 4096 exec/s: 1280716 rss: 42Mb L: 99/132 MS: 1 EraseBytes-
#47450821	REDUCE cov: 101 ft: 299 corp: 62/1300b lim: 4096 exec/s: 1282454 rss: 42Mb L: 39/132 MS: 4 PersAutoDict-ChangeBinInt-ChangeBinInt-EraseBytes- DE: "\001\000\000\000"-
#49171553	REDUCE cov: 101 ft: 299 corp: 62/1299b lim: 4096 exec/s: 1260809 rss: 42Mb L: 20/132 MS: 2 EraseBytes-ChangeBit-
#50652060	REDUCE cov: 101 ft: 299 corp: 62/1297b lim: 4096 exec/s: 1266301 rss: 42Mb L: 50/132 MS: 2 ChangeASCIIInt-EraseBytes-
#51606962	REDUCE cov: 101 ft: 299 corp: 62/1296b lim: 4096 exec/s: 1258706 rss: 42Mb L: 19/132 MS: 2 CopyPart-EraseBytes-
#59151162	REDUCE cov: 101 ft: 299 corp: 62/1295b lim: 4096 exec/s: 1258535 rss: 42Mb L: 35/132 MS: 5 ShuffleBytes-CMP-CopyPart-ChangeByte-EraseBytes- DE: "\377\023"-
#59176359	REDUCE cov: 101 ft: 299 corp: 62/1292b lim: 4096 exec/s: 1259071 rss: 42Mb L: 32/132 MS: 2 EraseBytes-CrossOver-
#63431956	REDUCE cov: 101 ft: 299 corp: 62/1289b lim: 4096 exec/s: 1268639 rss: 42Mb L: 5/132 MS: 2 EraseBytes-ChangeBit-
#67108864	pulse  cov: 101 ft: 299 corp: 62/1289b lim: 4096 exec/s: 1266204 rss: 42Mb
#76126045	REDUCE cov: 101 ft: 299 corp: 62/1288b lim: 4096 exec/s: 1268767 rss: 42Mb L: 20/132 MS: 4 ChangeBit-PersAutoDict-InsertByte-EraseBytes- DE: "\001\000\000\000"-
#84385375	NEW    cov: 101 ft: 300 corp: 63/1413b lim: 4096 exec/s: 1278566 rss: 42Mb L: 125/132 MS: 5 ChangeBit-InsertByte-PersAutoDict-CrossOver-CopyPart- DE: "\377\023"-
#85064566	REDUCE cov: 101 ft: 300 corp: 63/1409b lim: 4096 exec/s: 1269620 rss: 42Mb L: 121/132 MS: 1 EraseBytes-
#85792248	REDUCE cov: 101 ft: 300 corp: 63/1408b lim: 4096 exec/s: 1280481 rss: 42Mb L: 98/132 MS: 2 EraseBytes-InsertByte-
#87101685	REDUCE cov: 101 ft: 306 corp: 64/1506b lim: 4096 exec/s: 1280907 rss: 42Mb L: 98/132 MS: 2 ChangeBinInt-CrossOver-
#87451706	NEW    cov: 101 ft: 307 corp: 65/1604b lim: 4096 exec/s: 1267416 rss: 42Mb L: 98/132 MS: 1 CrossOver-
#88627109	REDUCE cov: 101 ft: 307 corp: 65/1599b lim: 4096 exec/s: 1266101 rss: 42Mb L: 116/132 MS: 3 InsertByte-EraseBytes-CopyPart-
#89105870	REDUCE cov: 101 ft: 316 corp: 66/1715b lim: 4096 exec/s: 1272941 rss: 42Mb L: 116/132 MS: 1 CrossOver-
#89420346	NEW    cov: 101 ft: 317 corp: 67/1831b lim: 4096 exec/s: 1277433 rss: 42Mb L: 116/132 MS: 1 ChangeBit-
#92848361	REDUCE cov: 101 ft: 317 corp: 67/1829b lim: 4096 exec/s: 1271895 rss: 42Mb L: 21/132 MS: 5 CMP-CrossOver-EraseBytes-PersAutoDict-EraseBytes- DE: "\377\377\377\377\377\377\377\024"-"\000\000\000\011"-
#92904900	REDUCE cov: 101 ft: 317 corp: 67/1825b lim: 4096 exec/s: 1272669 rss: 42Mb L: 17/132 MS: 4 ChangeByte-PersAutoDict-ChangeBinInt-EraseBytes- DE: "\011\000\000@"-
#93510597	REDUCE cov: 101 ft: 317 corp: 67/1817b lim: 4096 exec/s: 1263656 rss: 42Mb L: 9/132 MS: 1 EraseBytes-
#98468754	REDUCE cov: 101 ft: 317 corp: 67/1814b lim: 4096 exec/s: 1278814 rss: 42Mb L: 95/132 MS: 2 ChangeByte-EraseBytes-
#98920359	REDUCE cov: 101 ft: 317 corp: 67/1813b lim: 4096 exec/s: 1268209 rss: 42Mb L: 50/132 MS: 3 CrossOver-ChangeASCIIInt-EraseBytes-
#104862548	REDUCE cov: 101 ft: 317 corp: 67/1812b lim: 4096 exec/s: 1278811 rss: 42Mb L: 12/132 MS: 4 CopyPart-CopyPart-EraseBytes-ChangeBit-
#110316158	REDUCE cov: 101 ft: 317 corp: 67/1811b lim: 4096 exec/s: 1268001 rss: 42Mb L: 19/132 MS: 5 ShuffleBytes-ChangeByte-EraseBytes-ChangeBinInt-CrossOver-
#112079005	REDUCE cov: 101 ft: 317 corp: 67/1809b lim: 4096 exec/s: 1273625 rss: 42Mb L: 10/132 MS: 2 EraseBytes-ChangeBit-
#114473799	REDUCE cov: 101 ft: 317 corp: 67/1801b lim: 4096 exec/s: 1271931 rss: 42Mb L: 12/132 MS: 4 ShuffleBytes-CrossOver-EraseBytes-ChangeBinInt-
#117621846	REDUCE cov: 101 ft: 317 corp: 67/1795b lim: 4096 exec/s: 1264751 rss: 42Mb L: 13/132 MS: 2 ChangeBinInt-EraseBytes-
#120135863	REDUCE cov: 101 ft: 317 corp: 67/1788b lim: 4096 exec/s: 1264588 rss: 42Mb L: 14/132 MS: 2 CrossOver-EraseBytes-
#120371644	REDUCE cov: 101 ft: 317 corp: 67/1786b lim: 4096 exec/s: 1267069 rss: 42Mb L: 12/132 MS: 1 EraseBytes-
#120866157	REDUCE cov: 101 ft: 317 corp: 67/1785b lim: 4096 exec/s: 1272275 rss: 42Mb L: 11/132 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#121071618	REDUCE cov: 101 ft: 317 corp: 67/1784b lim: 4096 exec/s: 1274438 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#130983977	REDUCE cov: 101 ft: 317 corp: 67/1783b lim: 4096 exec/s: 1271689 rss: 42Mb L: 20/132 MS: 4 InsertByte-InsertByte-ChangeBit-EraseBytes-
#134217728	pulse  cov: 101 ft: 317 corp: 67/1783b lim: 4096 exec/s: 1266204 rss: 42Mb
#141117031	REDUCE cov: 101 ft: 317 corp: 67/1779b lim: 4096 exec/s: 1271324 rss: 42Mb L: 11/132 MS: 4 CopyPart-ChangeByte-EraseBytes-CrossOver-
#141274847	REDUCE cov: 101 ft: 317 corp: 67/1778b lim: 4096 exec/s: 1272746 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#142163399	REDUCE cov: 101 ft: 317 corp: 67/1776b lim: 4096 exec/s: 1269316 rss: 42Mb L: 8/132 MS: 2 ChangeByte-EraseBytes-
#153236734	DONE   cov: 101 ft: 317 corp: 67/1776b lim: 4096 exec/s: 1266419 rss: 42Mb
###### Recommended dictionary. ######
"\032\000\000\000\000\000\000\000" # Uses: 1637804
"\377\377\377\377" # Uses: 1648237
"\011\000\000@" # Uses: 1646066
" \000\000\020" # Uses: 1648268
"O\000\000\000\000\000\000\000" # Uses: 1635988
"\001\000\000\000" # Uses: 1643559
"\000\000\000\011" # Uses: 1645917
"\005\000\000\000" # Uses: 1426171
"\377\023" # Uses: 924389
"\377\377\377\377\377\377\377\024" # Uses: 565265
###### End of recommended dictionary. ######
Done 153236734 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.RzKvsy0DF4 corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.YtT6XsOR8d corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"Y\000" # Uses: 905
"\302\000\000\000" # Uses: 881
"\376\377\377\360" # Uses: 943
"X\000\000\000\000\000\000\000" # Uses: 850
"H\000\000\000\000\000\000\000" # Uses: 871
"\377\017" # Uses: 839
"\014\000\000\000\000\000\000\000" # Uses: 832
":\000\000\000\000\000\000\000" # Uses: 816
"\001\000\000\000\000\000\000\007" # Uses: 777
"\001\000\000\000\000\000\000p" # Uses: 776
"I\000\000\000\000\000\000\000" # Uses: 818
"\377\377\377\023" # Uses: 804
"\000\024" # Uses: 823
"\200\001\000\000\000\000\000\000" # Uses: 766
"M\000" # Uses: 797
"\032\000\000\000" # Uses: 740
"\335\000\000\000\000\000\000\000" # Uses: 783
"[\000\000\000" # Uses: 804
"\377\377\377\377\377\377\377\003" # Uses: 763
"\001\000\000\000\000\000\000\013" # Uses: 741
"=\000" # Uses: 699
"\201\000\000\000\000\000\000\003" # Uses: 688
"\001\000\000\000\000\000\000\004" # Uses: 655
"\005\000\000\000\000\000\000\000" # Uses: 685
"\376\377\377\377\377\377\377\017" # Uses: 677
"\374\000" # Uses: 708
"\000\000\000\000\000\000\000^" # Uses: 638
"\000\000\000\000\000\000\000\261" # Uses: 650
"\003\000\000\000\000\000\000\200" # Uses: 622
"\000[" # Uses: 654
"\270\001\000\000\000\000\000\000" # Uses: 637
"\034\000" # Uses: 571
"K\000" # Uses: 565
"\000U" # Uses: 587
",\000\000\000" # Uses: 549
"\015\000\000\000" # Uses: 491
"\001\000\000\000\000\000\000\177" # Uses: 499
"\000\000\000\000\000\000\000\010" # Uses: 503
"\273\000\000\000" # Uses: 480
"\376\372\372\372" # Uses: 474
"S\000\000\000\000\000\000\000" # Uses: 470
"\376\377\377\377\000\000\000\000" # Uses: 451
"\263\000\000\000\000\000\000\000" # Uses: 421
"\377\377\377\377\377\377\377\032" # Uses: 431
"\011\000\000\000\000\000\000\000" # Uses: 426
"\001\011" # Uses: 436
"\377\007" # Uses: 421
"\000\000\000\271" # Uses: 411
"\000\000\000\014" # Uses: 407
"\000\000\000\000\000\000\000\007" # Uses: 428
"\035\000\000\000" # Uses: 396
"\377\377\377\022" # Uses: 388
"\017\000" # Uses: 390
"\000\023" # Uses: 383
"\000\000\000\033" # Uses: 358
"\000\000\000\001" # Uses: 322
"\014\000\000\000" # Uses: 287
"\002\000\000\000" # Uses: 335
"\004UUUUUUU" # Uses: 311
"\000\000\000\000\000\000\000\006" # Uses: 310
"\001\000\000\376" # Uses: 259
"\377\377\377Z" # Uses: 275
"i\000\000\000\000\000\000\000" # Uses: 240
"\376\000\000\000" # Uses: 249
"\030\000" # Uses: 238
"\001\000\000\000\000\000\000 " # Uses: 214
"\377\377\377\377\377\377\377Q" # Uses: 171
"\377+" # Uses: 180
"\000\000\000\000\000\000\001\000" # Uses: 186
"J\000" # Uses: 190
"\377\377\377\377\377\377\002\034" # Uses: 172
"\177\001\000\000\000\000\000\000" # Uses: 150
"\377\377\377\377\377\377\377\031" # Uses: 154
"\000\000\000\000\000\000\000A" # Uses: 125
"\001\000\000\000\000\000\000\001" # Uses: 68
"\000\000\000\000\000\000\000\013" # Uses: 37
"\257\000\000\000\000\000\000\000" # Uses: 35
"\000\002\000\000\000\000\000\000" # Uses: 0
###### End of recommended dictionary. ######
Done 1854744 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.YtT6XsOR8d corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.uQh65XVw0l corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\006\000\000\000\000\000\000\000" # Uses: 282
"7\000\000\000" # Uses: 310
"\000-" # Uses: 285
"\377\377\377\377\377\006/\177" # Uses: 281
"l\000" # Uses: 240
"\377\377\377\377\377\377\377\031" # Uses: 300
"\000\000\017\340" # Uses: 254
"\030\030\030\030\030\030\350\342" # Uses: 280
"\033\000\000\000\000\000\000\000" # Uses: 279
"\000)" # Uses: 283
"\013\013\012\013\013\013\013\013\013\013\013" # Uses: 243
"\000\000\000\000\000\000\000\017" # Uses: 291
"!\002\000\000\000\000\000\000" # Uses: 259
"\\\000\000\000" # Uses: 261
"\030\030\030\0305\030\030e" # Uses: 246
"C\000\000\000" # Uses: 240
"\022\000\000\000\000\000\000\000" # Uses: 216
"\377\377\377\377\377\377\377?" # Uses: 232
"\001\017" # Uses: 226
"\003\000" # Uses: 221
"\003\000\000\000" # Uses: 208
"\001\000\000\000\000\000\000\020" # Uses: 214
"@\000\000\000\000\000\000\000" # Uses: 210
"\030\030\030\030\030\030\030\030\030\030\030\030\030\005\000\000\000\000\000\000\000\030se" # Uses: 189
"\001\000\000\000\000\000\000L" # Uses: 193
"e=ff" # Uses: 201
"\001\032" # Uses: 203
",,,,,,,," # Uses: 228
"\000\000\000\356" # Uses: 190
"\377\377\016\340" # Uses: 206
"\000\000\000," # Uses: 200
"\013\013\013\013\013\013\013\013\022\013\013" # Uses: 202
"\013\033\013\365\363\013\013\013\013\013\263" # Uses: 192
"\000\000\000\000\000\000\000@" # Uses: 177
"Y\000" # Uses: 166
"\013\013\013}\377\3774\377\377\377\377" # Uses: 189
"\013\013\013\013\013\013\013\013\013\013\022" # Uses: 175
"T\000" # Uses: 195
"UUUUUUU\005" # Uses: 179
"\000\000\000\000\000\000\000\013" # Uses: 165
"\001\000\000\000\000\000\000 " # Uses: 129
"\377\377" # Uses: 150
"\001\177" # Uses: 144
"\377\377\377\001" # Uses: 116
"\030\030\230\030\030\000\000\000" # Uses: 111
"\030\030\030\030\030\030\036\000" # Uses: 106
"\030\000\032\030\030\030\030\005" # Uses: 105
"\013\013\013\013=\013\013\013\013\013\013" # Uses: 111
"\013\013\013\013\013\013\013\013\013\013\013\013\020\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\022\013\033\013\013\013\013\013\013\013\013\013\013\013\013\013\013" # Uses: 109
"F\000" # Uses: 98
"\3775" # Uses: 104
"\377\377\377\377\377\012\016\320" # Uses: 92
"\000\030\000\000\000\000\000\000" # Uses: 97
"UUUU\030\030\030\030\030\030\030\030\030\030\030\030\030\030\007\000\000\000\000\000\000\000\030\030\030\030\0308\030\030ec-_etch-m\006UUUUUUU\030\030\030\030\030\030\030\030\030\030\030\030" # Uses: 83
"\013\013\013\012\013\013\013\013\013\013\013" # Uses: 83
"\001\252\252\252\252\252\252\252" # Uses: 97
"\015\000" # Uses: 81
"\013\013?\013\013\013\012\013\013\013\013" # Uses: 83
"\001Q" # Uses: 77
"\000\000\030sec-_" # Uses: 67
"\377\377\377\377\377\377\377\002" # Uses: 75
"\030\036\000\007\000\000\000\000" # Uses: 76
"\377\377\377\377\377\377\377a" # Uses: 74
"\005\000" # Uses: 56
"\036\000\007\000\000\000\000\000" # Uses: 55
"!\000\000\000\000\000\000\000" # Uses: 50
"\013\013\000\000\375\377\377\377\377\377\377" # Uses: 47
"\013\013\013\000\000\000\000\000\000\000\000" # Uses: 55
"\377\014" # Uses: 47
"set-cookie" # Uses: 27
"vvrvvvvvvv\355vvvvvozilla/5.0 (x10vvv\001\000\000\000\000\004\260\351vvvrvvvvvvvvvizvolvvvl" # Uses: 47
"\030\030\350\342\030\030\030\030" # Uses: 48
"\001N" # Uses: 40
"\030\030\030\030\030\030\005\000" # Uses: 12
"\011\011\011\011\011\011\315\011\011" # Uses: 14
"\030\030\030\030\030\0300\030" # Uses: 18
"\001\006\000\000\000\000\000\000" # Uses: 11
"   \020\020\020\020\020\020\020\020\020\020\020\020\020" # Uses: 0
###### End of recommended dictionary. ######
Done 1687719 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.uQh65XVw0l corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.UAdUmMaBSw corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\007\000\000\000" # Uses: 850
"l\000\000\000\000\000\000\000" # Uses: 916
"\177\000\000\000\000\000\000\000" # Uses: 848
"\377\377\377\377\377\377\377\001" # Uses: 902
"\001\000\000\000\000\000\002\307" # Uses: 855
"\001\000\000\000\000\000\000\000" # Uses: 885
"\000\000(\334" # Uses: 879
"\377\377\377\377\377\377\377\236" # Uses: 851
"\001@\000\242" # Uses: 868
"\001\011" # Uses: 813
"\001\000\000\000\000\000\001\011" # Uses: 836
"\377\376" # Uses: 855
"\002\000\000\000\000\000\000\000" # Uses: 857
"\211\001\000\000\000\000\000\000" # Uses: 832
"0\000\000\000\000\000\000\000" # Uses: 790
"\377\377\377\377\377\377\002 " # Uses: 867
"\373\377\010\000" # Uses: 805
"\000j" # Uses: 815
"\000\000\000\000\000\000\000\002" # Uses: 809
"\350\000\000\000\000\000\000\000" # Uses: 817
"\000\000\000\000\000\000\000\020" # Uses: 781
"\377\377\377\377\377\377\377\003" # Uses: 857
"\357\377\373\000" # Uses: 788
"\371\344\020\000" # Uses: 789
"\273nb\000" # Uses: 772
"\000\011" # Uses: 770
"u\000\000\000\000\000\000\000" # Uses: 731
"\377gp," # Uses: 767
"\336`\000\000" # Uses: 768
"\377#6\006" # Uses: 727
"\000\000\000\000\000\000\000x" # Uses: 733
"\000\372\314A" # Uses: 669
"I\000\000\000\000\000\000\000" # Uses: 671
"\200\351\351\000" # Uses: 686
"\346)\000\000" # Uses: 657
"\001\000\000\000\000\000\000\012" # Uses: 695
"\001\000\000\000\000\000\001\301" # Uses: 667
"q\000\000\000\000\000\000\000" # Uses: 697
"\356\001\000\000\000\000\000\000" # Uses: 657
"\330\007\000\000" # Uses: 606
"\353\376\001\000" # Uses: 640
"\321\377\013\000" # Uses: 596
"\032\000\000\000\000\000\000\000" # Uses: 617
"\004\026\000\000" # Uses: 624
"V\216\216\000" # Uses: 611
"\000\000\000\000\000\000\000\027" # Uses: 548
"\001\000\000\000\000\000\000\001" # Uses: 557
"\001\000\000\000\000\000\000\300" # Uses: 525
"\377\377\377\377\377\377\3776" # Uses: 480
"\377\377\377\377\377\377\377E" # Uses: 482
"\377\021" # Uses: 459
"\377\343\376\255" # Uses: 491
"\267\027" # Uses: 452
"\023\000\000\000" # Uses: 388
"\011\000" # Uses: 394
"\226*1\000" # Uses: 358
"\377\036\035{" # Uses: 395
"M\376j\000" # Uses: 324
"\024\000\000\000" # Uses: 328
"\034\002" # Uses: 281
"`\373\003\000" # Uses: 263
"\224\372\177\000" # Uses: 264
"\000\001\000\000\000\000\000\000" # Uses: 252
"\351\000\000\000\000\000\000\000" # Uses: 243
"\000\002\374\210" # Uses: 241
"\012\000\000\000\000\000\000\000" # Uses: 203
"\311\000\000\000\000\000\000\000" # Uses: 232
"\001\000\000\000\000\000\000\010" # Uses: 200
"j\270\270\000" # Uses: 152
"\377\022\376V" # Uses: 139
"\020\001\000\000\000\000\000\000" # Uses: 135
"\000\000\000\000\000\000\000\024" # Uses: 91
"_\000\000\000\000\000\000\000" # Uses: 91
"\365\000\000\000\000\000\000\000" # Uses: 59
"r\011\000\000\000\000\000\000" # Uses: 52
"\227\260\266\000" # Uses: 50
"\314\002" # Uses: 36
"\377\005" # Uses: 0
###### End of recommended dictionary. ######
Done 1830621 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.UAdUmMaBSw corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.SQDcZIp2w2 corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000\027" # Uses: 595
"Q\001\000\000\000\000\000\000" # Uses: 677
"\357\006" # Uses: 686
"\002\000\000\000\000\000\000\000" # Uses: 653
"\037W" # Uses: 596
"\000\000\037\326" # Uses: 629
"\002\252\252\252\252\252\252\253" # Uses: 630
"\367 " # Uses: 584
"\001\000\000\000\000\000\0013" # Uses: 593
"\377\377\005\212" # Uses: 648
"\026\000\000\000\000\000\000\000" # Uses: 580
"\006\000\000\000" # Uses: 578
"\377\377\020s" # Uses: 553
"\340\033" # Uses: 605
"\000\000\007\263" # Uses: 537
"n\020\000\000" # Uses: 556
"\000\000\000\000\000\000\000\025" # Uses: 527
"\000\000\000\000\000\000\000%" # Uses: 562
"\000\000\000\000\000\000\000U" # Uses: 519
"\000\000\000\000\000\000\000P" # Uses: 513
"\001\000\000\000\000\000\001\264" # Uses: 541
"\260\000\000\000\000\000\000\000" # Uses: 561
"\374\006\000\000" # Uses: 488
"[\000\000\000" # Uses: 491
"\000\000\000\005" # Uses: 519
"\012\000\000\000\000\000\000\000" # Uses: 521
"\024\000" # Uses: 472
"\200\000\000\000\000\000\000\000" # Uses: 485
"\377\377\022\024" # Uses: 445
"Q\000\000\000\000\000\000\000" # Uses: 426
"!{" # Uses: 445
"\377\377\014\374" # Uses: 403
"\325\002\000\000\000\000\000\000" # Uses: 425
"\377\023" # Uses: 434
"\214\001\000\000\000\000\000\000" # Uses: 420
"H\000" # Uses: 368
"\001\000\000\000\000\000\000S" # Uses: 406
"\377\377\377\023" # Uses: 368
",\236" # Uses: 406
"\377\377\377\377\377\377\377H" # Uses: 400
"t\006\000\000" # Uses: 372
"\001\000\000#" # Uses: 387
"\001\021" # Uses: 390
"p\005\000\000" # Uses: 395
"\377\377\377\232" # Uses: 355
"\001\000\000\000\000\000\000\014" # Uses: 360
"\222\000\000\000\000\000\000\000" # Uses: 310
"\377\017" # Uses: 330
"\000\024\000\000" # Uses: 322
"\357\000\000\000\000\000\000\000" # Uses: 305
"\320\000\000\000\000\000\000\000" # Uses: 299
"\332\006" # Uses: 292
"STH\000" # Uses: 244
"V\000\000\000\000\000\000\000" # Uses: 214
"\377wxx" # Uses: 196
"3\000\000\000\000\000\000\000" # Uses: 222
"\000\000\000\000\000\000\001>" # Uses: 202
"\377\377\377\377\377\377\377\003" # Uses: 222
"\253\252\252\252\252\252\252\012" # Uses: 216
"\001\000\000\000\000\000\000\217" # Uses: 199
"\377\377\377\000" # Uses: 133
"\377\377\007\346" # Uses: 105
"\024\030" # Uses: 87
"\020\377\377\377\377\377\377\377" # Uses: 102
"\027\001\000\000\000\000\000\000" # Uses: 102
"\020)\000\000\000\000\000\000" # Uses: 82
"\377\377\377\377\377\377\377\304" # Uses: 85
"s\011" # Uses: 82
"\026\000\000\000" # Uses: 89
"\000\000\037W" # Uses: 75
"\377\377\036\027" # Uses: 56
"\030\000\000\000\000\000\000\000" # Uses: 58
"s\000\000\000\000\000\000\000" # Uses: 45
"\252\252\252\252\252\252\252\002" # Uses: 36
"\000\006" # Uses: 10
"\377\024" # Uses: 14
"\006\262" # Uses: 6
"\000[" # Uses: 6
###### End of recommended dictionary. ######
Done 3648982 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.SQDcZIp2w2 corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.Ui3yx5EqRq corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#15378144	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 174751 rss: 42Mb L: 145/2061 MS: 5 CopyPart-ShuffleBytes-ChangeBit-PersAutoDict-EraseBytes- DE: "\000\000"-
#15415355	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175174 rss: 42Mb L: 134/2061 MS: 1 EraseBytes-
#15453087	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 173630 rss: 42Mb L: 340/2061 MS: 2 CrossOver-EraseBytes-
#15462187	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 173732 rss: 42Mb L: 823/2061 MS: 5 CrossOver-EraseBytes-ChangeASCIIInt-InsertByte-ChangeByte-
#15533952	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 174538 rss: 42Mb L: 33/2061 MS: 5 ShuffleBytes-ShuffleBytes-EraseBytes-ShuffleBytes-ChangeBit-
#15889380	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 174608 rss: 42Mb L: 339/2061 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#15966003	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175450 rss: 42Mb L: 19/2061 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#16067239	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 174643 rss: 42Mb L: 18/2061 MS: 1 EraseBytes-
#16114480	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175157 rss: 42Mb L: 47/2061 MS: 1 EraseBytes-
#16190747	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175986 rss: 42Mb L: 44/2061 MS: 2 EraseBytes-CrossOver-
#16296998	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175236 rss: 42Mb L: 32/2061 MS: 1 EraseBytes-
#16477694	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175294 rss: 42Mb L: 325/2061 MS: 1 EraseBytes-
#16622170	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 174970 rss: 42Mb L: 324/2061 MS: 1 EraseBytes-
#16746822	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 176282 rss: 42Mb L: 1978/2061 MS: 2 EraseBytes-InsertByte-
#16777216	pulse  cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 176602 rss: 42Mb
#16981341	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175065 rss: 42Mb L: 313/2061 MS: 4 ChangeBit-ChangeBit-ChangeBit-EraseBytes-
#16984643	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175099 rss: 42Mb L: 43/2061 MS: 2 ChangeASCIIInt-EraseBytes-
#17054314	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175817 rss: 42Mb L: 242/2061 MS: 1 EraseBytes-
#17175336	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 175258 rss: 42Mb L: 21/2061 MS: 2 ChangeBit-EraseBytes-
#17308219	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 176614 rss: 42Mb L: 38/2061 MS: 3 ChangeASCIIInt-EraseBytes-CrossOver-
#17339315	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 176931 rss: 42Mb L: 36/2061 MS: 1 EraseBytes-
#17432552	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 176086 rss: 42Mb L: 35/2061 MS: 2 ChangeBit-EraseBytes-
#18447603	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 177380 rss: 42Mb L: 310/2061 MS: 1 EraseBytes-
#18512618	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 178005 rss: 42Mb L: 31/2061 MS: 5 EraseBytes-CrossOver-ChangeBinInt-CopyPart-EraseBytes-
#18643132	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 177553 rss: 42Mb L: 44/2061 MS: 4 ChangeBit-CrossOver-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\010"-
#18678115	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 177886 rss: 42Mb L: 308/2061 MS: 3 EraseBytes-ShuffleBytes-CrossOver-
#18694522	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 178043 rss: 42Mb L: 1390/2061 MS: 2 CopyPart-EraseBytes-
#19132479	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 177152 rss: 42Mb L: 34/2061 MS: 2 CopyPart-EraseBytes-
#19237456	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 178124 rss: 42Mb L: 30/2061 MS: 2 ShuffleBytes-EraseBytes-
#19387738	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 177869 rss: 42Mb L: 32/2061 MS: 2 CopyPart-EraseBytes-
#19496479	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 177240 rss: 42Mb L: 31/2061 MS: 1 EraseBytes-
#19548201	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 177710 rss: 42Mb L: 1388/2061 MS: 2 ChangeASCIIInt-EraseBytes-
#21201081	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 179670 rss: 42Mb L: 165/2061 MS: 5 CrossOver-ChangeASCIIInt-ChangeByte-ChangeASCIIInt-EraseBytes-
#21277257	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 178800 rss: 42Mb L: 155/2061 MS: 1 EraseBytes-
#21309336	REDUCE cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 179070 rss: 42Mb L: 24/2061 MS: 4 CrossOver-ShuffleBytes-EraseBytes-EraseBytes-
#21632566	DONE   cov: 133 ft: 569 corp: 141/16Kb lim: 4096 exec/s: 178781 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 47925
"\014\000" # Uses: 50995
"\000\000\000\000\000\000\000\000" # Uses: 48348
"\377\377\377\377\377\377\377\020" # Uses: 48399
"\000\000\000\000" # Uses: 50086
"W\216\000\000\000\000\000\000" # Uses: 48082
"\003\000\000\000\000\000\000\000" # Uses: 48239
"\"\000\000\000\000\000\000\000" # Uses: 48420
"\000\023" # Uses: 51091
"\000\000" # Uses: 50797
"\000\000\000\002" # Uses: 50312
"\001\000\000\000" # Uses: 50359
"\377\377\377\013" # Uses: 49708
"\001\000" # Uses: 50538
"\004\000\000\000" # Uses: 50127
"\377\377" # Uses: 50878
"\001\000\000\000\000\000\000\000" # Uses: 48299
"\000\000\000\000\000\000\000\010" # Uses: 47710
"\363\004\001\000\000\000\000\000" # Uses: 47894
"2\000\000\000" # Uses: 49957
"\036\000" # Uses: 50297
"\000\000\000\004" # Uses: 48829
"\377\377\377\014" # Uses: 48471
"\377\377\377\001" # Uses: 48563
"\377\377\377\377\377\377\3776" # Uses: 46782
"\013\000\000\000" # Uses: 48424
"\377\207" # Uses: 49028
"\021+\006\000\000\000\000\000" # Uses: 46549
"\027\000\000\000\000\000\000\000" # Uses: 46185
"\000\017" # Uses: 47561
"\000\000\000\000\000\000\000\023" # Uses: 44349
"\000\000\000\017" # Uses: 44764
"\007\000\000\000\000\000\000\000" # Uses: 41776
"\001\000\000\000\000\000\000\001" # Uses: 41219
"\024\000\000\000" # Uses: 42339
"\001\000\000\002" # Uses: 41823
"\261Y\000\000\000\000\000\000" # Uses: 39236
"\377\004" # Uses: 38821
"\000\000\000\024" # Uses: 36054
"\001\011" # Uses: 32897
"V\005\000\000\000\000\000\000" # Uses: 29701
###### End of recommended dictionary. ######
Done 21632566 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.Ui3yx5EqRq corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.t6d8Qb2zLi corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"oca`|io" # Uses: 495
"\033\000" # Uses: 488
"pros" # Uses: 482
"pro" # Uses: 497
"ctae" # Uses: 491
"\201\377\377\377" # Uses: 489
"locati" # Uses: 487
"\377\377\377\377\377\377\377\037" # Uses: 486
"ton" # Uses: 451
"\001\000\000\001" # Uses: 393
"cnnt-let" # Uses: 440
"lllllllh" # Uses: 423
"\000\000\000\003" # Uses: 458
"\005\000" # Uses: 416
"\377\377\377\215" # Uses: 387
"\377\377\377\377\377\377\377\010" # Uses: 400
"\2231\017\033" # Uses: 396
"\000\000\000\000\000\000\000\243" # Uses: 412
"v\000\000\000\000\000\000\000" # Uses: 380
"\001\002" # Uses: 411
"proxy-authenticaue" # Uses: 353
"toncenh" # Uses: 331
"roua-thyate" # Uses: 360
"locatiop" # Uses: 403
"\001\021" # Uses: 314
"\377\377\377\377\377\377\377\007" # Uses: 327
"nnt-leth" # Uses: 334
"co.tent-le" # Uses: 365
"proaet" # Uses: 335
"prhenticate" # Uses: 323
"\377\377\377\377\377\377\377\017" # Uses: 328
"contentgth" # Uses: 353
"content-l#ethg" # Uses: 289
"conetntlng-hte" # Uses: 280
"\377\377\377\034" # Uses: 252
"oac|ion" # Uses: 280
"coxn" # Uses: 248
"\303\226\302\275a" # Uses: 290
"rsng" # Uses: 249
"conne-ltt" # Uses: 252
"UUUUUUU\005" # Uses: 223
"co" # Uses: 214
"proae1" # Uses: 214
"sokme" # Uses: 240
"toncgn" # Uses: 225
"uproate" # Uses: 200
"\252\252\252\252\252\252\252\012" # Uses: 239
"c0oat" # Uses: 209
"pry" # Uses: 204
"conteln-et" # Uses: 194
"proae0" # Uses: 191
"\001\000\000\006" # Uses: 195
"\377\377\000\227" # Uses: 189
"tran" # Uses: 165
"proxy-aucate" # Uses: 170
"ate" # Uses: 171
"\013\000\000\000" # Uses: 169
"proxy-at-lnethg" # Uses: 162
"\001\000\000\007" # Uses: 143
"\001n\263\344S\006\353>" # Uses: 129
"tiroxy-authenticate" # Uses: 140
"~s" # Uses: 110
"proxy-aethen" # Uses: 82
"\000\000\000\000\000\000\000w" # Uses: 57
"content-l#et" # Uses: 68
"content-lnet" # Uses: 57
"\377\002" # Uses: 66
"pte" # Uses: 46
"pr-le" # Uses: 46
"toe" # Uses: 28
"-6\361\214" # Uses: 23
"d\000\000\000" # Uses: 25
"conne-lt" # Uses: 22
"\261\374\037\323" # Uses: 16
"\377\377\377\007" # Uses: 14
"transfer-encoding" # Uses: 11
"locaen" # Uses: 4
"\377\020" # Uses: 1
###### End of recommended dictionary. ######
Done 1675284 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.t6d8Qb2zLi corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.LBUjKs5J3b corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"00\356 OK" # Uses: 1564
"caniot:" # Uses: 1628
"12\032" # Uses: 1526
"\001\000\000\000\000\000\000\004" # Uses: 1512
"\377\377\377Z" # Uses: 1472
"\001\000\0014" # Uses: 1528
"5\270\253" # Uses: 1376
"clo4" # Uses: 1353
"7aJ\014" # Uses: 1255
"5\001" # Uses: 1342
"\373\265\3106" # Uses: 1307
"\377\377\377\377\377\213und" # Uses: 1249
"\377\377\377Y" # Uses: 1277
"hx]" # Uses: 1297
"00SMod" # Uses: 1219
"-9999999\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377ion:" # Uses: 1145
"5678y" # Uses: 1237
"0u" # Uses: 1226
"\377\377\377\377\377\377\001\201" # Uses: 1202
"\377\377\377\377\377\377\377>" # Uses: 1169
"\377\377\377YLo\374" # Uses: 1273
"-n1\322\232\232h" # Uses: 1198
".\001" # Uses: 1212
"hHtno" # Uses: 1150
"\377\377\004\027" # Uses: 1191
"\007\016\0127" # Uses: 1076
"TUUUUUU\005" # Uses: 1041
"00\354OK" # Uses: 1078
"-69146hHtno1" # Uses: 1112
"-691230453\0011" # Uses: 1126
"\005\000\000\000\000\000\000\000" # Uses: 1065
"01SMod" # Uses: 1030
"\014\014\011\014\011\011\011x" # Uses: 996
"\377\377\377\377\377\377\377\034" # Uses: 933
"\377\377\377\377\377\377\377\015" # Uses: 924
"\001Loc" # Uses: 897
"\377\377\377\003" # Uses: 925
"\014\014\011\011::\014  4 ." # Uses: 916
"\373\373\373\373\373\373\373\373\373\373HTTP/1.1 301????????[?\255on:" # Uses: 841
"\352\000\000\000\000\000\000\000" # Uses: 951
"\014\014\014\014\014\014\014\014\014\014\014\014\014\014\014&\014\014\014\014\014\014\014\014\014647\010896123" # Uses: 780
"htt\377p://foo/bar\270\224\232\206=\344\300\366\374" # Uses: 810
"ca\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\240\377\377\377\377itaOc*:Mo\314 y" # Uses: 780
"\237\373\204\033" # Uses: 852
"?Loc00 Moted" # Uses: 869
"Moted" # Uses: 776
"oKa6" # Uses: 727
"hHt-t" # Uses: 702
"\231\225\023\000\000\000\000\000" # Uses: 701
"7aJN" # Uses: 684
"\000\000\001-" # Uses: 617
"\377\377\"\243" # Uses: 643
"HTTP/1.1 301 Moted" # Uses: 630
"\000\000\000\000\000\000\016\355" # Uses: 601
"http://foo/baOJa6y=\354\366\374" # Uses: 543
"\242\"\343\343\343\343\343\017" # Uses: 563
"4\001\000\000" # Uses: 556
"\377\377\377\377\377\377\377\254" # Uses: 561
"http:/Ob/\221ao/fJa6y=\344\366\374" # Uses: 503
"\014\014e" # Uses: 559
"\242\"\343\343\343\343ud" # Uses: 483
"12601z" # Uses: 466
"http://foo/baOJa5y=\344\366\374" # Uses: 480
"http://foo/baOJa3y=\344\366\374" # Uses: 437
"http://foo/bar?key=\344\366\374" # Uses: 419
"http://foo/baOJa\033\002=\344\366\374" # Uses: 436
"\377\377\002\220" # Uses: 457
"h1tn:" # Uses: 430
"hHthtaKo" # Uses: 311
"hHtn3" # Uses: 208
"\377\377\3777" # Uses: 213
"hH\240n:" # Uses: 216
"/\001\000\000" # Uses: 165
"\004\220" # Uses: 158
"\377\377\001Z" # Uses: 95
"\313\000\000\000" # Uses: 96
"-\001\000\000" # Uses: 25
"\001\000\000\000\000\000\000\006" # Uses: 18
###### End of recommended dictionary. ######
Done 3482384 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.LBUjKs5J3b corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.gGSI6uUR4K corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\002\002" # Uses: 1242
"\330\241\277\322" # Uses: 1294
"2*" # Uses: 1338
"\377\377\377\377\377\377\377\001" # Uses: 1289
"u\354\032>" # Uses: 1258
"\377\377\377\001" # Uses: 1304
"MQXf" # Uses: 1153
"VUUUUUU\005" # Uses: 1179
"\001\000\000\000\000\000\003\022" # Uses: 1240
"7OKy" # Uses: 1145
"q2\366\313" # Uses: 1158
"\001\000\037\220" # Uses: 1177
"9PK\350" # Uses: 1114
"\310\000\000\000\000\000\000\000" # Uses: 1063
"F\000\000\000\000\000\000\000" # Uses: 1097
"/\362\015\257" # Uses: 1130
"\000\000\000\000\000\000\002\225" # Uses: 1075
"4*" # Uses: 993
"\223Xd\217" # Uses: 1049
"\030E\341}" # Uses: 1012
"\377\377\377\234" # Uses: 1018
"990\022" # Uses: 999
"$1" # Uses: 1017
"\365//\017" # Uses: 940
"\231\001\000\000\000\000\000\000" # Uses: 934
"\377\377\377\377\377\377\377\006" # Uses: 946
"\010\000\000\000" # Uses: 905
"\010\000\000\000\000\000\000\000" # Uses: 951
"\002<ab" # Uses: 917
"\377\377\377\021" # Uses: 858
"\234\377\377\377" # Uses: 844
"ransfer-Encoding: chuK" # Uses: 773
"\327\315" # Uses: 773
"\023\000\000\000" # Uses: 686
"\005\000" # Uses: 704
"\235\377\377\377" # Uses: 763
"u9rC" # Uses: 695
"OK" # Uses: 682
"P\276\233P" # Uses: 721
"\213\000\000\000\000\000\000\000" # Uses: 657
"J\332U\016" # Uses: 646
"\252\252\252\252\252\252\252\012" # Uses: 635
"\254W\263\332" # Uses: 637
"\216\376\377\377" # Uses: 628
"5: o" # Uses: 602
"\377\377\377\003" # Uses: 571
"\377\377\377\377\377\377\003y" # Uses: 583
"fH\331\027" # Uses: 559
"\213\213\265\033" # Uses: 506
"x\260\212n" # Uses: 523
"1OKy" # Uses: 396
"\200\377\377\377\377\377\377\377" # Uses: 469
"\376\377\377\234" # Uses: 415
"\317\254(\200" # Uses: 427
"\001\003" # Uses: 383
"\343\210\016\353" # Uses: 361
"\227\001\312." # Uses: 323
"2]" # Uses: 316
"\345\007\036W" # Uses: 294
"\377\377\377\007" # Uses: 303
"5D o" # Uses: 297
"-/L 2" # Uses: 323
"\000\000\000\001" # Uses: 267
"\217\376\377\377" # Uses: 253
"7x\376\247" # Uses: 256
"1Ky" # Uses: 259
"\001\000\000\022" # Uses: 261
"' K" # Uses: 221
"TP" # Uses: 182
"\377\377\377\022" # Uses: 114
"\206\374\365n" # Uses: 78
"\251\241\015\025" # Uses: 75
"\277\334\030w" # Uses: 88
"K\335\036(" # Uses: 78
"\220@X\016" # Uses: 35
"\2272\\\204" # Uses: 43
"\000\005" # Uses: 25
"\003\000\000\000" # Uses: 23
###### End of recommended dictionary. ######
Done 2482751 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.gGSI6uUR4K corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.QEg02l3dpl corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000\000\000\000\000\003" # Uses: 54866
"\020\000\000\000\000\000\000\000" # Uses: 55131
"\000\000\000\000\000\000\000\006" # Uses: 55088
"\000\000\000\000\000\000\000\000" # Uses: 54912
"\377\377\377\377\242\026\000\000" # Uses: 54663
"\377\377b\377\242\026\000\000" # Uses: 54674
"\377\377\377\377\377\377\377Z" # Uses: 54523
"\273\000" # Uses: 55515
"\377\377\377\366" # Uses: 55501
"\000\000\000\004" # Uses: 54881
"\377\377\377\354" # Uses: 54874
"\377\377\375\377\242\026\000\000" # Uses: 54364
"T\000\000\000\000\000\000\000" # Uses: 54486
"\377\377\373\377\\\352\000\000" # Uses: 54437
"\376\377\377\027" # Uses: 54755
"\377\337\377\377\242\026\000\000" # Uses: 54469
"\375\000\000\000\000\000\000\000" # Uses: 54554
"\001\000\000\000\000\000\000&" # Uses: 54475
"\377\026\377\242\377\377\000\000" # Uses: 54256
"\377\001\000\000S\026\000\000" # Uses: 53741
"\001\000\000\233" # Uses: 54241
"\377\377\377o" # Uses: 54589
"\364\377\377\377" # Uses: 54200
"\001\000\000\000\000\000\000\033" # Uses: 54490
"\000\000\000\000\000\000\000\"" # Uses: 54023
"\377\017" # Uses: 54566
"\001\000\000\000\000\000\000:" # Uses: 53716
"i\000\000\000\000\000\000\000" # Uses: 54140
"\001\000\000\000\000\000\000\020" # Uses: 53668
"\001]" # Uses: 53956
"\000\352" # Uses: 53896
"\001\000\000\015" # Uses: 53641
"X\000\000\000\000\000\000\000" # Uses: 53577
"\377\377\377\377\377\377\377\353" # Uses: 53252
"\367\377\377\377" # Uses: 53957
"\377\377\377\317" # Uses: 53517
"\377\001" # Uses: 53881
"\000\010" # Uses: 53136
"Q\377\377\377" # Uses: 52962
"\377\377\377\377\242\026\352\000" # Uses: 52370
"\377\000\377\026\000\000\000\"" # Uses: 52487
"\001\000\000\000\000\000\000." # Uses: 52201
"\226\377\377\377" # Uses: 52092
"chrom?uo.\300rg" # Uses: 50902
"\352\377\377\377" # Uses: 51997
"\000\000\000\000\000\000\000\013" # Uses: 51797
"\001\000\000\016" # Uses: 52113
"\377X\000\000\000\000\000\000" # Uses: 51396
"\000\000\000\374" # Uses: 51312
"\001\000\000\000\000\000\000+" # Uses: 51081
"\377\377\377\322" # Uses: 51106
"\001\373" # Uses: 50741
"N\377\377\377" # Uses: 50006
"\377\377\377\3772\026\000\000" # Uses: 49154
"\377\004" # Uses: 49643
"'\000\000\000\000\000\000\000" # Uses: 48787
"\001\013" # Uses: 49038
"\001\000\000h" # Uses: 49352
"\0012\000h" # Uses: 48430
"\377\377\377\241" # Uses: 47566
"\000\000\000\000\242\026\000\000" # Uses: 47436
"\370\377\377\377" # Uses: 47104
"\205\377\377\377" # Uses: 47028
"\000\000\000\325" # Uses: 44492
"\371\377\377\377\242\026\000\000" # Uses: 42431
"\001\335" # Uses: 41789
"\335\000" # Uses: 41274
"\000\000\000\371" # Uses: 41153
"\377\377\377\000\242\026\000\000" # Uses: 39621
"\365\000" # Uses: 39532
"\377\377\377\353" # Uses: 33051
"\001\004" # Uses: 27237
"\001\000\000\000\000\000\000\315" # Uses: 26464
"\362\000\000\000" # Uses: 21802
"\377\377~\377\242\026\000\001" # Uses: 18465
"\256\264\000\000\000\000\000\000" # Uses: 17701
"\376\000" # Uses: 11293
"\001\256" # Uses: 10531
###### End of recommended dictionary. ######
Done 65036442 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.QEg02l3dpl corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.iu0nUS0Srd corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"--------" # Uses: 1577
"------------.Type" # Uses: 1487
"\000\000\000\023" # Uses: 1604
"\377\377\377\377\377\377\377\033" # Uses: 1506
"kedSPKContentType" # Uses: 1423
"jSequence" # Uses: 1518
"\377\377)y~\203\361n" # Uses: 1541
"Veion" # Uses: 1559
"\001\000" # Uses: 1707
"ke" # Uses: 1640
"e\377\377\377" # Uses: 1575
"-----------_----gVrns" # Uses: 1408
"Notype" # Uses: 1553
"Block" # Uses: 1504
"NotAftgr" # Uses: 1479
"NotA)tg" # Uses: 1496
"kedSP" # Uses: 1539
"N---------r-sV-eion" # Uses: 1339
"\377\377\376p" # Uses: 1420
"\267\003\000\000" # Uses: 1504
"VersintentTe" # Uses: 1357
"NotA)tgr" # Uses: 1480
"\001\000\000\000\000\000\000#" # Uses: 1332
"Convenj" # Uses: 1371
"\252\000\000\000" # Uses: 1427
"K\000\000\000\000\000\000\000" # Uses: 1420
"\000\000\000\004" # Uses: 1404
"\000\000\000\000\000\000\000&" # Uses: 1316
"BloVersio" # Uses: 1251
"---------------------------Version" # Uses: 1074
":lockedSPKContentType" # Uses: 1127
"Se\357\277\275\357\277\275" # Uses: 1273
"\376\377\377\377\377\377\377\003" # Uses: 1186
"Sequence-" # Uses: 1137
"\000\360" # Uses: 1232
"\000\000\000\014" # Uses: 1223
"\010\000\000\000" # Uses: 1244
"poyNte" # Uses: 1236
"\272\000\000\000" # Uses: 1264
"jSequence\357\277" # Uses: 1135
"\377\377\377\377\377\377\377\003" # Uses: 1193
"\016\000\000\000\000\000\000\000" # Uses: 1174
"ion" # Uses: 1200
"%\000\000\000" # Uses: 1125
"Noer" # Uses: 1144
"Vekersion" # Uses: 987
"N--------" # Uses: 1026
"Versnt" # Uses: 973
"Blocke`SPKtType" # Uses: 855
"\376\377\377\363" # Uses: 1029
"D\376\377\377" # Uses: 929
"jSequence\357\277\275" # Uses: 863
"\017\000\000\000\000\000\000\000" # Uses: 905
"\374\377\377\377" # Uses: 935
"Vjjjjjj" # Uses: 830
"\376\377\377\303" # Uses: 807
"Sd--------llersion" # Uses: 685
"\001\000\000\000\000\000\000\016" # Uses: 780
"--------{Versio" # Uses: 699
"N---S" # Uses: 762
"\0006" # Uses: 695
"------------ce" # Uses: 580
"\377\377\377\377\377\377\377\177" # Uses: 641
"\001\000\000\000\000\000\000\004" # Uses: 651
"\010\000\000\000\000\000\000\000" # Uses: 604
"\001\000\000\000\000\000\000\021" # Uses: 607
"\377\377\377\004" # Uses: 545
"\001\000\000\000\000\000\000\025" # Uses: 407
"BloctType" # Uses: 364
"ContV------V" # Uses: 328
"\004\000" # Uses: 414
"---------" # Uses: 329
"\377\377\377\377\377\377\3773" # Uses: 342
"\376\377\377\357" # Uses: 136
"\324\377\377\377" # Uses: 141
"\361\000\000\000\000\000\000\000" # Uses: 125
"ersion" # Uses: 141
"NotAfTer" # Uses: 83
###### End of recommended dictionary. ######
Done 4899393 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.iu0nUS0Srd corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.Y8hY87IYkP corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#1225510	REDUCE cov: 187 ft: 587 corp: 94/23Kb lim: 4096 exec/s: 51062 rss: 42Mb L: 192/1600 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#1243925	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 51830 rss: 42Mb L: 2511/2511 MS: 5 ChangeBit-ShuffleBytes-CrossOver-CopyPart-CopyPart-
#1246935	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 51955 rss: 42Mb L: 2454/2454 MS: 5 ChangeBinInt-EraseBytes-PersAutoDict-ChangeASCIIInt-CopyPart- DE: "\000\000\000\020"-
#1251988	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 52166 rss: 42Mb L: 2284/2284 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#1301245	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 52049 rss: 42Mb L: 96/2284 MS: 2 ChangeBinInt-EraseBytes-
#1341815	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 51608 rss: 42Mb L: 165/2284 MS: 5 ChangeASCIIInt-InsertByte-ChangeASCIIInt-PersAutoDict-EraseBytes- DE: "]\000\000\000\000\000\000\000"-
#1342357	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 51629 rss: 42Mb L: 134/2284 MS: 2 ChangeByte-EraseBytes-
#1346279	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 51779 rss: 42Mb L: 124/2284 MS: 2 ChangeBinInt-EraseBytes-
#1352140	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 52005 rss: 42Mb L: 119/2284 MS: 1 EraseBytes-
#1358146	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 50301 rss: 42Mb L: 114/2284 MS: 1 EraseBytes-
#1359357	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 50346 rss: 42Mb L: 97/2284 MS: 1 EraseBytes-
#1376945	REDUCE cov: 187 ft: 588 corp: 95/25Kb lim: 4096 exec/s: 50997 rss: 42Mb L: 96/2284 MS: 3 PersAutoDict-InsertByte-EraseBytes- DE: "\001\000\000\000"-
#1378169	REDUCE cov: 187 ft: 589 corp: 96/25Kb lim: 4096 exec/s: 51043 rss: 42Mb L: 101/2284 MS: 4 ChangeBinInt-CrossOver-PersAutoDict-ChangeBit- DE: "\002\000\000\000"-
#1400951	REDUCE cov: 187 ft: 589 corp: 96/25Kb lim: 4096 exec/s: 51887 rss: 42Mb L: 2214/2214 MS: 2 ChangeASCIIInt-EraseBytes-
#1423447	REDUCE cov: 187 ft: 589 corp: 96/25Kb lim: 4096 exec/s: 50837 rss: 42Mb L: 96/2214 MS: 1 EraseBytes-
#1448952	REDUCE cov: 187 ft: 589 corp: 96/25Kb lim: 4096 exec/s: 51748 rss: 42Mb L: 2187/2187 MS: 5 CopyPart-CrossOver-InsertByte-ShuffleBytes-EraseBytes-
#1451902	REDUCE cov: 187 ft: 589 corp: 96/25Kb lim: 4096 exec/s: 50065 rss: 42Mb L: 96/2187 MS: 5 ChangeBinInt-CrossOver-EraseBytes-CMP-CMP- DE: "\001\000\000\000"-"\000\003"-
#1793250	REDUCE cov: 187 ft: 589 corp: 96/25Kb lim: 4096 exec/s: 49812 rss: 42Mb L: 2177/2177 MS: 3 CrossOver-EraseBytes-PersAutoDict- DE: "\000\000\000\020"-
#2097152	pulse  cov: 187 ft: 589 corp: 96/25Kb lim: 4096 exec/s: 49932 rss: 42Mb
#2156409	REDUCE cov: 187 ft: 590 corp: 97/26Kb lim: 4096 exec/s: 50149 rss: 42Mb L: 960/2177 MS: 4 CopyPart-ChangeBit-ChangeBinInt-CrossOver-
#2157924	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 50184 rss: 42Mb L: 612/2177 MS: 5 InsertByte-InsertByte-PersAutoDict-ShuffleBytes-EraseBytes- DE: "\000\000\000\000\000\000\000f"-
#2172806	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 49381 rss: 42Mb L: 508/2177 MS: 2 InsertRepeatedBytes-EraseBytes-
#2191455	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 49805 rss: 42Mb L: 328/2177 MS: 4 ShuffleBytes-ChangeBinInt-CopyPart-EraseBytes-
#2194762	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 49880 rss: 42Mb L: 241/2177 MS: 2 ShuffleBytes-EraseBytes-
#2201630	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 50037 rss: 42Mb L: 150/2177 MS: 3 ChangeBinInt-ChangeBinInt-EraseBytes-
#2217771	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 50403 rss: 42Mb L: 148/2177 MS: 1 EraseBytes-
#2226893	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 49486 rss: 42Mb L: 103/2177 MS: 2 CopyPart-EraseBytes-
#2327426	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 49519 rss: 42Mb L: 102/2177 MS: 3 CopyPart-ChangeBinInt-EraseBytes-
#2365265	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 50324 rss: 42Mb L: 99/2177 MS: 4 ShuffleBytes-PersAutoDict-PersAutoDict-EraseBytes- DE: "\377\377"-"\252\252\252\252\252\252\252\012"-
#2527208	REDUCE cov: 187 ft: 590 corp: 97/25Kb lim: 4096 exec/s: 49553 rss: 42Mb L: 2144/2144 MS: 3 ChangeASCIIInt-InsertRepeatedBytes-EraseBytes-
#3027597	REDUCE cov: 187 ft: 592 corp: 98/25Kb lim: 4096 exec/s: 49632 rss: 42Mb L: 231/2144 MS: 4 CopyPart-ShuffleBytes-InsertRepeatedBytes-CrossOver-
#3068194	NEW    cov: 187 ft: 594 corp: 99/25Kb lim: 4096 exec/s: 49487 rss: 42Mb L: 423/2144 MS: 2 CrossOver-CrossOver-
#3069561	REDUCE cov: 187 ft: 594 corp: 99/25Kb lim: 4096 exec/s: 49509 rss: 42Mb L: 227/2144 MS: 2 ChangeByte-EraseBytes-
#3082682	REDUCE cov: 187 ft: 594 corp: 99/25Kb lim: 4096 exec/s: 49720 rss: 42Mb L: 224/2144 MS: 1 EraseBytes-
#3096730	NEW    cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49947 rss: 42Mb L: 830/2144 MS: 3 InsertRepeatedBytes-ShuffleBytes-CopyPart-
#3157056	REDUCE cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49329 rss: 42Mb L: 820/2144 MS: 1 EraseBytes-
#3218874	REDUCE cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49521 rss: 42Mb L: 804/2144 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#3281263	REDUCE cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49716 rss: 42Mb L: 98/2144 MS: 4 ShuffleBytes-ChangeBinInt-CrossOver-EraseBytes-
#3320889	REDUCE cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49565 rss: 42Mb L: 741/2144 MS: 1 EraseBytes-
#3358395	REDUCE cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49388 rss: 42Mb L: 421/2144 MS: 1 EraseBytes-
#3729996	REDUCE cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49733 rss: 42Mb L: 736/2144 MS: 1 EraseBytes-
#3801442	REDUCE cov: 187 ft: 596 corp: 100/26Kb lim: 4096 exec/s: 49369 rss: 42Mb L: 418/2144 MS: 1 EraseBytes-
#4164068	REDUCE cov: 187 ft: 598 corp: 101/28Kb lim: 4096 exec/s: 49572 rss: 42Mb L: 2144/2144 MS: 1 PersAutoDict- DE: "\377\377\377\377"-
#4194304	pulse  cov: 187 ft: 598 corp: 101/28Kb lim: 4096 exec/s: 49932 rss: 42Mb
#4372674	REDUCE cov: 187 ft: 598 corp: 101/28Kb lim: 4096 exec/s: 49689 rss: 42Mb L: 97/2144 MS: 1 EraseBytes-
#5056249	REDUCE cov: 187 ft: 598 corp: 101/28Kb lim: 4096 exec/s: 49571 rss: 42Mb L: 416/2144 MS: 5 CrossOver-CMP-ChangeASCIIInt-InsertRepeatedBytes-EraseBytes- DE: "\001\000"-
#5979469	DONE   cov: 187 ft: 598 corp: 101/28Kb lim: 4096 exec/s: 49417 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\000" # Uses: 18336
"VUUUUUU\005" # Uses: 18147
"\000\000" # Uses: 18452
"\001\000\000\000" # Uses: 18384
"\377\377\377\377" # Uses: 18238
"%\272\376 \245+\275\021" # Uses: 18227
"\024\000\000\000\000\000\000\000" # Uses: 18336
"\377\377\377\377\377\377\377\000" # Uses: 18177
"\001\000" # Uses: 18523
"\001\000)\354\364\310\335q" # Uses: 18350
"\377\377\377\377\377\377\377\017" # Uses: 18133
"\000\000\000\000" # Uses: 18231
"\011\000\000\000\000\000\000\000" # Uses: 18222
"\000\000\000\020" # Uses: 18303
"\001\000\000\000\000\000\000\000" # Uses: 18018
"\377\377" # Uses: 18158
"\001\001" # Uses: 18187
"]\000\000\000\000\000\000\000" # Uses: 18080
"\005\000\000\000\000\000\000\000" # Uses: 18150
"\010\000\000\000\000\000\000\000" # Uses: 18064
"\252\252\252\252\252\252\252\012" # Uses: 17866
"\001\017" # Uses: 18078
"\002\000\000\000" # Uses: 18071
"\377\000\000\000\000\000\000\000" # Uses: 17708
"\003\000" # Uses: 17736
"\037\000\000\000\000\000\000\000" # Uses: 17214
"\021\000\000\000\000\000\000\000" # Uses: 16994
"\001\000\000\000\000\000\000\004" # Uses: 16959
"\000\000\000\000\000\000\000f" # Uses: 17069
"\000\003" # Uses: 13754
###### End of recommended dictionary. ######
Done 5979469 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.Y8hY87IYkP corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.XKtrx08O6E corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#6276276	REDUCE cov: 435 ft: 692 corp: 128/12673b lim: 4096 exec/s: 60348 rss: 43Mb L: 265/3537 MS: 1 EraseBytes-
#6287738	REDUCE cov: 435 ft: 692 corp: 128/12672b lim: 4096 exec/s: 60459 rss: 43Mb L: 151/3537 MS: 2 ChangeByte-EraseBytes-
#6301802	REDUCE cov: 435 ft: 693 corp: 129/13881b lim: 4096 exec/s: 60594 rss: 43Mb L: 1209/3537 MS: 4 CopyPart-CopyPart-ChangeBinInt-CopyPart-
#6332603	REDUCE cov: 435 ft: 693 corp: 129/13878b lim: 4096 exec/s: 60310 rss: 43Mb L: 146/3537 MS: 1 EraseBytes-
#6335260	REDUCE cov: 435 ft: 693 corp: 129/13872b lim: 4096 exec/s: 60335 rss: 43Mb L: 479/3537 MS: 2 PersAutoDict-EraseBytes- DE: "\000\014"-
#6367426	REDUCE cov: 435 ft: 693 corp: 129/13871b lim: 4096 exec/s: 60642 rss: 43Mb L: 118/3537 MS: 1 EraseBytes-
#6421612	REDUCE cov: 435 ft: 693 corp: 129/13869b lim: 4096 exec/s: 60581 rss: 43Mb L: 295/3537 MS: 1 EraseBytes-
#6424098	REDUCE cov: 435 ft: 693 corp: 129/13868b lim: 4096 exec/s: 60604 rss: 43Mb L: 49/3537 MS: 1 EraseBytes-
#6439900	REDUCE cov: 435 ft: 693 corp: 129/13864b lim: 4096 exec/s: 60185 rss: 43Mb L: 1205/3537 MS: 2 ShuffleBytes-EraseBytes-
#6447681	REDUCE cov: 435 ft: 693 corp: 129/13857b lim: 4096 exec/s: 60258 rss: 43Mb L: 288/3537 MS: 1 EraseBytes-
#6451963	REDUCE cov: 435 ft: 693 corp: 129/13856b lim: 4096 exec/s: 60298 rss: 43Mb L: 40/3537 MS: 2 ChangeByte-EraseBytes-
#6500144	REDUCE cov: 435 ft: 693 corp: 129/13852b lim: 4096 exec/s: 60186 rss: 43Mb L: 83/3537 MS: 1 EraseBytes-
#6550971	REDUCE cov: 435 ft: 693 corp: 129/13849b lim: 4096 exec/s: 60657 rss: 43Mb L: 298/3537 MS: 2 ChangeBit-EraseBytes-
#6565047	REDUCE cov: 435 ft: 693 corp: 129/13846b lim: 4096 exec/s: 60229 rss: 43Mb L: 295/3537 MS: 1 EraseBytes-
#6621441	REDUCE cov: 435 ft: 693 corp: 129/13845b lim: 4096 exec/s: 60194 rss: 43Mb L: 48/3537 MS: 4 CopyPart-ShuffleBytes-ChangeBit-EraseBytes-
#6676029	REDUCE cov: 435 ft: 693 corp: 129/13844b lim: 4096 exec/s: 60691 rss: 43Mb L: 294/3537 MS: 3 ChangeASCIIInt-ChangeByte-EraseBytes-
#6703565	REDUCE cov: 435 ft: 693 corp: 129/13841b lim: 4096 exec/s: 60392 rss: 43Mb L: 113/3537 MS: 1 EraseBytes-
#6739334	REDUCE cov: 435 ft: 693 corp: 129/13775b lim: 4096 exec/s: 60172 rss: 43Mb L: 3471/3471 MS: 4 ChangeBit-ShuffleBytes-ShuffleBytes-EraseBytes-
#6771044	REDUCE cov: 435 ft: 693 corp: 129/13722b lim: 4096 exec/s: 60455 rss: 43Mb L: 3418/3418 MS: 5 ShuffleBytes-ShuffleBytes-PersAutoDict-PersAutoDict-EraseBytes- DE: "K/\001\014\0370.2886162123008.0.0.0.1056"-"\007\000\000\000"-
#6851798	REDUCE cov: 435 ft: 693 corp: 129/13719b lim: 4096 exec/s: 60635 rss: 43Mb L: 1056/3418 MS: 4 PersAutoDict-ChangeBit-ShuffleBytes-CrossOver- DE: "\377\377\377\377"-
#6856919	REDUCE cov: 435 ft: 693 corp: 129/13710b lim: 4096 exec/s: 60680 rss: 43Mb L: 229/3418 MS: 1 EraseBytes-
#6887197	REDUCE cov: 435 ft: 693 corp: 129/13708b lim: 4096 exec/s: 60414 rss: 43Mb L: 144/3418 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#6892643	REDUCE cov: 435 ft: 693 corp: 129/13694b lim: 4096 exec/s: 60461 rss: 43Mb L: 1191/3418 MS: 1 EraseBytes-
#6945300	REDUCE cov: 435 ft: 693 corp: 129/13691b lim: 4096 exec/s: 60393 rss: 43Mb L: 129/3418 MS: 2 ChangeBit-EraseBytes-
#6946632	REDUCE cov: 435 ft: 693 corp: 129/13684b lim: 4096 exec/s: 60405 rss: 43Mb L: 3411/3411 MS: 2 InsertRepeatedBytes-EraseBytes-
#6951264	REDUCE cov: 435 ft: 693 corp: 129/13682b lim: 4096 exec/s: 60445 rss: 43Mb L: 142/3411 MS: 2 ChangeBinInt-EraseBytes-
#7009620	REDUCE cov: 435 ft: 693 corp: 129/13617b lim: 4096 exec/s: 60427 rss: 43Mb L: 991/3411 MS: 1 EraseBytes-
#7014911	REDUCE cov: 435 ft: 693 corp: 129/13615b lim: 4096 exec/s: 60473 rss: 43Mb L: 292/3411 MS: 1 EraseBytes-
#7037107	REDUCE cov: 435 ft: 693 corp: 129/13608b lim: 4096 exec/s: 60146 rss: 43Mb L: 285/3411 MS: 1 EraseBytes-
#7068229	REDUCE cov: 435 ft: 693 corp: 129/13606b lim: 4096 exec/s: 60412 rss: 43Mb L: 111/3411 MS: 2 CopyPart-EraseBytes-
#7093140	REDUCE cov: 435 ft: 693 corp: 129/13605b lim: 4096 exec/s: 60625 rss: 43Mb L: 110/3411 MS: 1 EraseBytes-
#7143336	REDUCE cov: 435 ft: 693 corp: 129/13603b lim: 4096 exec/s: 60536 rss: 43Mb L: 108/3411 MS: 1 EraseBytes-
#7157679	REDUCE cov: 435 ft: 693 corp: 129/13602b lim: 4096 exec/s: 60148 rss: 43Mb L: 146/3411 MS: 3 CopyPart-EraseBytes-InsertRepeatedBytes-
#7183425	REDUCE cov: 435 ft: 693 corp: 129/13600b lim: 4096 exec/s: 60364 rss: 43Mb L: 127/3411 MS: 1 EraseBytes-
#7204306	REDUCE cov: 435 ft: 693 corp: 129/13598b lim: 4096 exec/s: 60540 rss: 43Mb L: 131/3411 MS: 1 EraseBytes-
#7208207	REDUCE cov: 435 ft: 693 corp: 129/13597b lim: 4096 exec/s: 60573 rss: 43Mb L: 153/3411 MS: 1 EraseBytes-
#7220470	REDUCE cov: 435 ft: 693 corp: 129/13530b lim: 4096 exec/s: 60170 rss: 43Mb L: 924/3411 MS: 3 ShuffleBytes-ChangeASCIIInt-EraseBytes-
#7275560	DONE   cov: 435 ft: 693 corp: 129/13530b lim: 4096 exec/s: 60128 rss: 43Mb
###### Recommended dictionary. ######
"\015\000\000\000" # Uses: 21578
"\000\000\000\000\000\000\000\012" # Uses: 20403
"\001\000\000\000\000\000\000\000" # Uses: 20545
" \000\000\020" # Uses: 21124
"\377\377\377\177" # Uses: 21328
"(\000\000\000\000\000\000\000" # Uses: 20699
"\000\000\000\026" # Uses: 21470
"\000\000\000\012" # Uses: 21347
"K/\001\014\0370.2886162123008.0.0.0.1056" # Uses: 16446
"\377\377\377\020" # Uses: 21285
"\003\000\000\000" # Uses: 21349
"\001\000\000\000" # Uses: 21119
"13.0" # Uses: 21133
"\000\000\000\000\000\000\000-" # Uses: 19983
"\014\007198.1" # Uses: 19620
"\001\000\000\200" # Uses: 19814
"\377\177" # Uses: 19648
"\201\000\000\000" # Uses: 18783
"\001\014\0071468" # Uses: 18331
"\000\000\000\000\000\000\000\000" # Uses: 17738
"\377\377\377\377\377\377\005\020" # Uses: 17718
"\000\000\000\000\000\000\003e" # Uses: 17176
"268435455.1.2.1125899729960832.175921858517292.217201163698048.5" # Uses: 12016
"\202\001\0317461.81.1477993.105.105.105.125.105.105.105.126.126.126.126.1" # Uses: 11763
"\001\000\000\000\000\000\001!" # Uses: 15619
"\001\000\000\244" # Uses: 15285
"\001\000\001y" # Uses: 15450
"\000\014" # Uses: 15980
"\000\000\000\377" # Uses: 14667
"/\001\014J105.0.0.0.0.0.0.0.0.1.0.0.0.105.105.105.126.1.12.7.49.52.54." # Uses: 10117
"\035\001\000\000" # Uses: 13679
"\377\377\000\027" # Uses: 12568
"\313\000\000\000" # Uses: 12706
"0.44.38574377.105162634.561940472833930.267954108.38574336.0.385" # Uses: 8346
"\001\000" # Uses: 11973
"\007\000\000\000" # Uses: 7719
"44.107.16381.125.125.16317.125.125.2.0.0.0.0.0.0" # Uses: 2195
"\377\377\377\377" # Uses: 2989
">\001\000\000\000\000\000\000" # Uses: 2801
###### End of recommended dictionary. ######
Done 7275560 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.XKtrx08O6E corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.egWPhfsLoL corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\271\000\000\000\000\000\000\000" # Uses: 35345
"\277\000\000\034" # Uses: 36148
"\241\000\000\003" # Uses: 35659
"\026\000\000@" # Uses: 35734
"\001\000\000\016" # Uses: 36219
"c1\0230\021\006\003u\004\010" # Uses: 35741
"\027\000\000\000" # Uses: 35606
"\001\000\000\000\000\000\000\001" # Uses: 35369
"\001\000\000\000" # Uses: 35786
"\004U\006" # Uses: 35821
"\000\000" # Uses: 35503
"\000\000\000\000\000\000\000\021" # Uses: 35639
"\004\000\000\200" # Uses: 35881
"\001\000\000\000\000\000\0001" # Uses: 35502
"ls" # Uses: 35106
"/-" # Uses: 35056
"\000\000\001" # Uses: 35634
"U\004\006" # Uses: 35391
"\001\000\000\000\000\000\000\004" # Uses: 34455
"--=o'bb" # Uses: 34686
"U\004S" # Uses: 34694
"\377\011" # Uses: 34599
"\014\000\000\320\000\000\000\0000\"" # Uses: 33901
"\000\000\000\266" # Uses: 34170
"/\000\000\000\000\000\000\000" # Uses: 34245
"\355\000\000\000\000\000\000\000" # Uses: 33962
"U\004[" # Uses: 34186
"U\004\252" # Uses: 33886
"]\004\006" # Uses: 33795
"\003\000\000\200" # Uses: 33630
"\377\377\377\377\377\377\377\003" # Uses: 33447
"\377\016" # Uses: 33804
"\001N" # Uses: 33050
"\374\320" # Uses: 33181
"\001\000\000\006" # Uses: 32721
"\001\000\000\000\000\000\000\021" # Uses: 32415
"\000\000\000\000\000\000\000\017" # Uses: 32432
"\001\252\252\252\252\252\252\252" # Uses: 32479
"=\004\006" # Uses: 32971
"!\000\000\000\000\000\000\000" # Uses: 32024
"\000\000\000\000\000\000\000\004" # Uses: 31816
"\377\377\377\007" # Uses: 31710
"\036\000\000\000\000\000\000\000" # Uses: 31497
"jp" # Uses: 31423
"\021\000\000\000" # Uses: 31473
"\237\000\000\003" # Uses: 31035
"\377\377\377\377\377\377\377\000" # Uses: 30863
"us" # Uses: 30918
"\000\000\000\000\000\000\000\014" # Uses: 30585
"\240\000\000\001" # Uses: 30815
"\251\000\000\000\000\000\000\000" # Uses: 30086
"\301\000\000\024" # Uses: 30112
"Ujp" # Uses: 29729
"\001\000\000\000\000\000\000:" # Uses: 28984
"\020\000\000 " # Uses: 28079
"\001\000\000\000\000\000\000\271" # Uses: 27978
"U\006\006" # Uses: 27995
"--o'bb" # Uses: 27034
"'\000\000\000\000\000\000\000" # Uses: 25594
"jp\010" # Uses: 24742
"\016\000\000@" # Uses: 22149
"\002\000\000\240" # Uses: 22456
"\201\000\000\010" # Uses: 22127
"\035\000\000 " # Uses: 21672
"\375\320" # Uses: 21853
"\377\377\377\377\377\377\377\001" # Uses: 17006
"\001\000\000\017" # Uses: 16516
"\377\377\377\237" # Uses: 15661
"\025\001\000\000\000\000\000\000" # Uses: 12383
"\000\000\000\000\000\000\000\002" # Uses: 12335
"3\000\000\000\000\000\000\000" # Uses: 12200
"\020\000" # Uses: 11692
"\020\000\000\000\000\000\000\000" # Uses: 5791
"c\003 ` a\000\000\000w" # Uses: 5673
"\000\000\000\000\000\000\000\363" # Uses: 3494
"\011\000\000\000\000\000\000\000" # Uses: 3552
"\377\376" # Uses: 3223
"&-\011\000\001\000\000\2400\"" # Uses: 939
###### End of recommended dictionary. ######
Done 53960743 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.egWPhfsLoL corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.n2l8oX7AUc corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#35084923	REDUCE cov: 713 ft: 1818 corp: 616/230Kb lim: 4580 exec/s: 330989 rss: 42Mb L: 127/2079 MS: 1 EraseBytes-
#35416769	REDUCE cov: 713 ft: 1818 corp: 616/230Kb lim: 4580 exec/s: 330997 rss: 42Mb L: 58/2079 MS: 1 EraseBytes-
#36790116	REDUCE cov: 713 ft: 1818 corp: 616/230Kb lim: 4580 exec/s: 325576 rss: 42Mb L: 39/2079 MS: 2 EraseBytes-ChangeBit-
#37101736	REDUCE cov: 713 ft: 1818 corp: 616/230Kb lim: 4580 exec/s: 322623 rss: 42Mb L: 1509/2079 MS: 5 ChangeByte-EraseBytes-PersAutoDict-ShuffleBytes-CopyPart- DE: "\377\376\377\377\377\377\377\377"-
#37132456	REDUCE cov: 713 ft: 1818 corp: 616/230Kb lim: 4580 exec/s: 322890 rss: 42Mb L: 1033/2079 MS: 5 InsertByte-InsertByte-PersAutoDict-InsertRepeatedBytes-EraseBytes- DE: "\362\003\000\000\000\000\000\000"-
#37207449	NEW    cov: 713 ft: 1820 corp: 617/231Kb lim: 4580 exec/s: 323543 rss: 42Mb L: 1039/2079 MS: 3 ChangeBit-CrossOver-CrossOver-
#37412570	REDUCE cov: 713 ft: 1820 corp: 617/231Kb lim: 4580 exec/s: 322522 rss: 42Mb L: 1131/2079 MS: 1 EraseBytes-
#37513463	REDUCE cov: 713 ft: 1820 corp: 617/231Kb lim: 4580 exec/s: 323391 rss: 42Mb L: 403/2079 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "|\001\000\000\000\000\000\000"-
#37549564	NEW    cov: 713 ft: 1821 corp: 618/232Kb lim: 4580 exec/s: 323703 rss: 42Mb L: 1039/2079 MS: 1 CopyPart-
#37947957	NEW    cov: 713 ft: 1822 corp: 619/233Kb lim: 4580 exec/s: 321592 rss: 42Mb L: 1039/2079 MS: 3 ChangeBinInt-CrossOver-CopyPart-
#38150108	NEW    cov: 713 ft: 1823 corp: 620/233Kb lim: 4580 exec/s: 320589 rss: 42Mb L: 40/2079 MS: 1 ChangeBinInt-
#38277081	REDUCE cov: 713 ft: 1823 corp: 620/233Kb lim: 4580 exec/s: 318975 rss: 42Mb L: 66/2079 MS: 3 InsertByte-EraseBytes-CMP- DE: "QNCA"-
#38385238	REDUCE cov: 713 ft: 1826 corp: 621/234Kb lim: 4580 exec/s: 319876 rss: 42Mb L: 269/2079 MS: 2 CMP-CopyPart- DE: "N:P}"-
#38462348	DONE   cov: 713 ft: 1826 corp: 621/234Kb lim: 4580 exec/s: 317870 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 222395
"\377\377\377\377\377\377\377f" # Uses: 68727
"\376\377\377\377\377\377\377\377" # Uses: 68975
"\000\000\000\000\000\000\000\000" # Uses: 69268
"\005\000\000\000\000\000\000\000" # Uses: 69107
"\377\376\377\377\377\377\377\377" # Uses: 68884
"\000\000D\326" # Uses: 68797
"\001\000\000\000\000\000\000\000" # Uses: 68739
"\307\000\000\000\000\000\000\000" # Uses: 68566
":\000\000\000\000\000\000\000" # Uses: 68993
"\202\001\000\000\000\000\000\000" # Uses: 68693
"MPS:" # Uses: 68868
"\377\377\377\377\377\377\377\377" # Uses: 68862
"\001\000\000\017" # Uses: 69046
"PNCA" # Uses: 68517
"<\316AP" # Uses: 68598
"\273\274\261\256" # Uses: 68844
"\377\377\377\377\377\377\000p" # Uses: 68255
"\021\000\000\000\000\000\000\000" # Uses: 68256
"\011\000\000\000\000\000\000\000" # Uses: 68094
"\371\261\274\276" # Uses: 68295
"^\001\000\000\000\000\000\000" # Uses: 68146
"\000\000\000\000\000\000\001l" # Uses: 68489
"\350]\004\000\000\000\000\000" # Uses: 68239
"!\001\000\000\000\000\000\000" # Uses: 67908
"P\270\275\236" # Uses: 67703
"ONC\323" # Uses: 68092
",CN\377" # Uses: 67923
"~\377\377\377\377\377\377\377" # Uses: 67447
"}P:N" # Uses: 67558
"\010\000\000\000\000\000\000\000" # Uses: 66631
",+++" # Uses: 65522
"\020AN\202" # Uses: 64418
"\377\377\377\377\377\377\3779" # Uses: 64290
"\227\001\000\000\000\000\000\000" # Uses: 62652
"\326\212\004\000\000\000\000\000" # Uses: 60496
"\356\000\000\000\000\000\000\000" # Uses: 60660
"MCA'" # Uses: 59610
"\201\001\000\000\000\000\000\000" # Uses: 58816
"\000\000\000\000\000\000\001\202" # Uses: 59177
"\000\000\000\000\000\000\000\377" # Uses: 56652
"\000\000\000\000\000\000\000\010" # Uses: 53969
"\017\001\000\000\000\000\000\000" # Uses: 53974
"|\001\000\000\000\000\000\000" # Uses: 51030
"\235\001\000\000\000\000\000\000" # Uses: 49626
"\001\000\000\000\000\000\001\236" # Uses: 48955
"\361\000\000\000\000\000\000\000" # Uses: 48216
"G\001\000\000\000\000\000\000" # Uses: 47626
"/\001\000\000\000\000\000\000" # Uses: 45356
"ONCA" # Uses: 45211
"\372\000\000\000\000\000\000\000" # Uses: 44181
"JCNP" # Uses: 40613
"\001\000\000\000\000\000\000\250" # Uses: 33440
"ONCJ" # Uses: 33175
"\370\003\000\000\000\000\000\000" # Uses: 29805
"\305\007\000\000\000\000\000\000" # Uses: 23964
"\001\000\000\000\000\000\000\010" # Uses: 18843
"\362\003\000\000\000\000\000\000" # Uses: 16805
"\363\003\000\000\000\000\000\000" # Uses: 15799
"\354\000\000\000\000\000\000\000" # Uses: 11732
"\366\000\000\000\000\000\000\000" # Uses: 10097
"QNCA" # Uses: 268
"N:P}" # Uses: 114
###### End of recommended dictionary. ######
Done 38462348 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.n2l8oX7AUc corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.qDTvqKt7Np corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\002" # Uses: 4211
"\001\000\000\000\000\000\004\000" # Uses: 4237
"\001\000\000\000\000\000\000\023" # Uses: 4334
"\002\000\000\000" # Uses: 4203
"\004\000\000\000" # Uses: 4164
"\000\000\000\000\000\000\000\026" # Uses: 4087
"\000\000\000\000\000\000\0012" # Uses: 4189
"\000\000\000\000\000\000\000\020" # Uses: 4092
"^\000\000\000\000\000\000\000" # Uses: 4056
"\377\377\377\377\377\377\377\015" # Uses: 4148
"\003\000" # Uses: 4034
"VUUUUUUU" # Uses: 3954
"8\003\000\000\000\000\000\000" # Uses: 3899
"\004\377\377\377\377\377\377\377" # Uses: 3849
"\012\000\000\000\000\000\000\000" # Uses: 3916
"\000\000\000\000\000\000\000\035" # Uses: 3878
"\000\000\000\000\000\000\000\017" # Uses: 3869
"\001\000\000\000\000\000\000\010" # Uses: 3809
"\253\252\252\252\252\252\252*" # Uses: 3806
" \000\000\000\000\000\000\000" # Uses: 3787
"\000\000\000\000\000\000\000:" # Uses: 3714
"\352\000\000\000\000\000\000\000" # Uses: 3765
"\340\001\000\000\000\000\000\000" # Uses: 3769
"\002\000" # Uses: 3710
"\001\001\000\000\000\000\000\000" # Uses: 3711
"\031\000\000\000\000\000\000\000" # Uses: 3626
"\000\001\000\000\000\000\000\000" # Uses: 3584
"\000\000\000\000\000\000\000\010" # Uses: 3557
"\377\377\377\377\377\377\377\006" # Uses: 3553
"\277\000\000\000\000\000\000\000" # Uses: 3425
"\001\000\000\000\000\000\000\015" # Uses: 3281
"c\000\000\000\000\000\000\000" # Uses: 3035
"\000\000\000\000\000\000\0008" # Uses: 2917
"UUUUUUUU" # Uses: 2967
"\377\377\377\377\377\377\000\025" # Uses: 2876
"\036\000\000\000\000\000\000\000" # Uses: 2841
"\014\000\000\000\000\000\000\000" # Uses: 2801
"\017\000\000\000\000\000\000\000" # Uses: 2676
"\000\000\000\000\000\000\000-" # Uses: 2656
"\000\000\000\000\000\000\0006" # Uses: 2549
"M\000\000\000\000\000\000\000" # Uses: 2301
"\001\000\000\000\000\000\000%" # Uses: 2268
"\377\377\377\377\377\377\377\376" # Uses: 2269
"\000\000\000\000\000\000\000\216" # Uses: 2096
"\217\000\000\000\000\000\000\000" # Uses: 2111
"\000\000\000\000\000\000\000)" # Uses: 2109
"\001\000\000\000\000\000\000\007" # Uses: 1987
"\021\016\000\000\000\000\000\000" # Uses: 1991
"\000\000\000\000\000\000\000\005" # Uses: 1833
"\001\003" # Uses: 1858
"\377\377\377\002" # Uses: 1774
"\001\000\000\000\000\000\001^" # Uses: 1712
"\001\000\000\000\000\000\001 " # Uses: 1748
";\000\000\000\000\000\000\000" # Uses: 1633
"\001\000\000\000\000\000\000\011" # Uses: 1600
"1\000\000\000\000\000\000\000" # Uses: 1593
"\000\000\000\000\000\000\000<" # Uses: 1465
"\240\000\000\000\000\000\000\000" # Uses: 1492
"\001\000\000\000\000\000\001\000" # Uses: 1319
"\001\000\000\000\000\000\000\320" # Uses: 1203
"\001\000\000\000\000\000\002t" # Uses: 1159
"\177\000\000\000\000\000\000\000" # Uses: 992
"\377\377\377\377\377\377\377\026" # Uses: 950
"\376\377\377\377\377\377\377\003" # Uses: 990
"\001\000\000\000\000\000\011\375" # Uses: 814
"\000\000\000\000\000\000\000C" # Uses: 746
"\377\002" # Uses: 637
"`\000\000\000\000\000\000\000" # Uses: 639
"\351\000\000\000\000\000\000\000" # Uses: 447
"\377\017\000\000\000\000\000\000" # Uses: 441
"\023\000\000\000\000\000\000\000" # Uses: 426
"\201\000\000\000\000\000\000\000" # Uses: 363
"\000\000\000\000\000\000\000\224" # Uses: 277
"\377\377\377\377\377\377\037\000" # Uses: 300
"\027\000\000\000\000\000\000\000" # Uses: 239
"\377\377\377\377\377\377\003\017" # Uses: 190
"\377\377\377\377\377\377\000\000" # Uses: 183
"\000\000\000\000\000\000\000\032" # Uses: 25
###### End of recommended dictionary. ######
Done 10441841 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.qDTvqKt7Np corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.O7tViMnd6w corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"0!0\011\006\005+\016\003\002\032\005\000\004\024\340\302\220\346\227\303s\267\363\001\371\206-m\253\316}\234\0110" # Uses: 3720
"\377\377\377\032" # Uses: 3734
"\001\000\000\030" # Uses: 3513
"\000\012" # Uses: 3466
"\000\000\000\006" # Uses: 3448
"\377\377\377\377\377\007\002\227" # Uses: 3572
"\001\036" # Uses: 3495
"\201\000" # Uses: 3543
"\001\000\000\000\000\000\000\002" # Uses: 3506
"\377\377\377\027" # Uses: 3363
"\377\377\377\377\377\377\377\005" # Uses: 3321
"\322\264^V\023\2432\352\306<F& \001y\314K\352O\265" # Uses: 3339
"\212\206\001\000\000\000\000\000" # Uses: 3400
"\001\000\000\000\000\000\000\004" # Uses: 3194
"\377\204" # Uses: 3352
"\000\000\000\000\000\000\000!" # Uses: 3227
"D\233\034[1\306\351\231\011fR>\012\003\000\000\000\000\000\000" # Uses: 3269
"h\371%\037o\257\003J\222\323\246\33149\026\313\373\3559b" # Uses: 3235
"U\035\021" # Uses: 3138
"\032\000\000\300" # Uses: 3060
"\377\377\377\351" # Uses: 3151
"\377\377\377\374" # Uses: 3157
"\000\000\000\001" # Uses: 3008
"U\035$" # Uses: 2905
"\001\000\000\000\000\000\000\035" # Uses: 2893
"\377\377\377\177" # Uses: 2882
"\376\377\377\377\377\377\377\377" # Uses: 2854
"\374\377\377\377\377\377\377\377" # Uses: 2904
"\001\000\000\000\000\000\000\001" # Uses: 2909
"\377\376" # Uses: 2737
"\012\000\000\000\000\000\000\000" # Uses: 2593
"test \000\000\000\000\000\000\000\001iate ca" # Uses: 2546
"\000\000\003" # Uses: 2536
"\000\000\000\033" # Uses: 2552
"\036\000\000\000\000\000\000\000" # Uses: 2425
"\210\000" # Uses: 2519
"\377\377\377\377\377\377\002_" # Uses: 2464
"\377\002" # Uses: 2467
"1\000\000\000\000\000\000\000" # Uses: 2515
"\000\233" # Uses: 2484
"\001\000\000\000\000\000\001\267" # Uses: 2388
"\000\000\000\000\000\000\000\003" # Uses: 2277
"\001\026" # Uses: 2413
"\022\001\000\000\000\000\000\000" # Uses: 2313
"*\333\365\221\331\016\016\271\021\032<\207\347\343\335m\370\270\231\307" # Uses: 2233
"\001\000\000\000\377\377\377\377" # Uses: 2355
"\336\225\237~:\214\330\213o\306\370\023G\002a\004\341~\257j" # Uses: 2354
"\253\001" # Uses: 2250
"\376\377\377\353" # Uses: 2266
"\377\377\007p" # Uses: 2136
"\277\002\000\000\000\000\000\000" # Uses: 2148
"\011\001" # Uses: 2071
"\011\000\000\000\000\000\000\000" # Uses: 2071
"\377\377\377\377\377\377\377\010" # Uses: 1964
"\377\377\377\377\3771\007\034" # Uses: 1875
"\244\001\000\000\000\000\000\000" # Uses: 1725
"\001\000\000\000\000\000\000D" # Uses: 1639
"\000\000\000\000\000\000\000D" # Uses: 1573
"\252\002\000\000\000\000\000\000" # Uses: 1402
"\377\377\377\024" # Uses: 1302
"\000\000\000\357" # Uses: 1297
"\000\000\000\000\000\000\005b" # Uses: 1204
"\002\000\000\200" # Uses: 1204
"\000\000\000\000\000\000\005&" # Uses: 1083
"\377\377\377\377\377\377\012\243" # Uses: 1041
"\377\377\377\377\377\377\000\200" # Uses: 977
"\033\000\000`" # Uses: 985
"t tsientermediate ca" # Uses: 1003
"0!0\011\006\005+\016\003\002\032\005\000\004\024\341\337\274H\031\342l\317E\002\036\354a\245\037\216\336\251N\344" # Uses: 943
"\001\000\010p" # Uses: 950
"\001\000\000\021" # Uses: 963
"\377\377\377\377\377\377\377\371" # Uses: 894
"\375\320" # Uses: 497
"\377\377\001\271" # Uses: 211
"Qw\2710\305Sw7m\017^\354k0|]\266R\264\313" # Uses: 236
"\005\000" # Uses: 140
"\000\000\000\000\000\000\002\260" # Uses: 117
"\011\004\000\000\000\000\000\000" # Uses: 39
###### End of recommended dictionary. ######
Done 13540813 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.O7tViMnd6w corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.129C0qU4Rx corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\002\000\000\000\000\000\000\000" # Uses: 23187
"2\006\001" # Uses: 23449
"\035\000\000\300" # Uses: 23365
"U\035 " # Uses: 23249
"U\035\016" # Uses: 23512
"\000\030" # Uses: 23774
">\004\000\000" # Uses: 23156
"+\004\001" # Uses: 23320
"~\377\377\377\377\377\377\377" # Uses: 23112
"\377\027" # Uses: 22948
"\001\027" # Uses: 23249
"=\000\000\000\000\000\000\000" # Uses: 22963
"\201\000\000\006" # Uses: 23162
"+\006\001\004\001\2027\025\012" # Uses: 22505
"\377\377\377\005" # Uses: 23271
"P\035\021" # Uses: 23090
"\377\377\377\377\377\377\377\006" # Uses: 22628
"\002\000\000\000" # Uses: 22902
"\000\000\000\000\000\000\000\023" # Uses: 22902
"U\026\023" # Uses: 22826
"\000\000" # Uses: 22994
"\331\035\036" # Uses: 22891
"U'\017" # Uses: 22832
"\200\000\000\036" # Uses: 22797
"5\000\000\000\000\000\000\000" # Uses: 22636
"\000\000\002l" # Uses: 22852
"\022\000\000 " # Uses: 22983
"\377\377\377\377\377\377\003\336" # Uses: 22559
"\001\000\000\000\000\000\000*" # Uses: 22440
"\377\026" # Uses: 22716
"\000\000\000\000\000\000\000\223" # Uses: 22407
"\200\000\000\010" # Uses: 22744
"\000\332" # Uses: 22416
"\277\000\000\012" # Uses: 22269
"\377\177" # Uses: 22277
"?\000\000\025" # Uses: 21986
"A\000\000\015" # Uses: 21816
"\001\000\000\000\000\000\000\222" # Uses: 21137
"U\025\037" # Uses: 21321
"\000\000\000\000\000\000\000\222" # Uses: 20936
"\001\000\000\000\000\000\000T" # Uses: 21303
"\006\000\000\200" # Uses: 21331
"\001\000\000\000\000\000\0000" # Uses: 20985
"\000\000\000\327" # Uses: 20887
"\000\000\000\000\000\000\000\010" # Uses: 21057
"\026\000" # Uses: 21214
"u\035%" # Uses: 21191
"\001\000\000\016" # Uses: 21448
"\015\000" # Uses: 21196
"\007\000" # Uses: 21068
"\030\000" # Uses: 21104
"\001\000" # Uses: 19521
"@\002\000\000" # Uses: 19326
" \000\000\000\000\000\000\000" # Uses: 18803
"\031\000\000\000" # Uses: 19148
"W\035%" # Uses: 18992
"\001\000\000\240" # Uses: 18471
"\201\000\000\000" # Uses: 18401
"\020\000\000\000" # Uses: 15245
"\374\377\377\377" # Uses: 14561
"\377\377\001\272" # Uses: 14197
"\001\000\000\200" # Uses: 14216
"\376\377\377\377\377\377\377\377" # Uses: 13820
"\017\000" # Uses: 13450
"\201\001\000\000\000\000\000\000" # Uses: 12946
"\001\000\000\006" # Uses: 11761
"+\006\001" # Uses: 11181
"\006\000\000\000" # Uses: 11240
"\240\000\000\003" # Uses: 10999
" \000\000\020" # Uses: 11103
",\000\000\000\000\000\000\000" # Uses: 10239
"\001\000V\025\\U\221\023" # Uses: 6166
"\240\000\000\000" # Uses: 6157
"\000\000\000\000" # Uses: 6171
",\005\000\000" # Uses: 4575
"\000\000\000\000\000\000\000\004" # Uses: 4179
"\377\377\377\377\377\377\002\306" # Uses: 4055
"\000\000\000\000\000\000\000\001" # Uses: 2429
###### End of recommended dictionary. ######
Done 28629383 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.129C0qU4Rx corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.1HetUwPTx1 corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
#25245334	DONE   cov: 400 ft: 1924 corp: 543/127Kb lim: 4096 exec/s: 208639 rss: 43Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 34298
"\377\377\377\377\377\377\377\003" # Uses: 34431
"\005\000\000\000\000\000\000\000" # Uses: 33981
"\200\000\000\000" # Uses: 34271
"\000\000\000\000\000\000\000\000" # Uses: 34204
"\177\000" # Uses: 34531
"\000\000\000\000\000\000\000\017" # Uses: 34125
"\377\377\377\377\377\001\\\020" # Uses: 33852
"\022\000\000\000" # Uses: 34050
"\377\377\377U" # Uses: 34305
"\377\377\377K" # Uses: 34265
"\266\000\000\000\000\000\000\000" # Uses: 33975
"\000\200" # Uses: 34241
"\377\377\377\377\377\377\377\377" # Uses: 33820
"\000\000\000D" # Uses: 34375
"K\000\000\000" # Uses: 33835
"\321\375" # Uses: 34227
"\320\375" # Uses: 34811
"\020\000\000\000" # Uses: 34105
"\377\377\003\012" # Uses: 34450
"\253\000\000\000\000\000\000\000" # Uses: 34239
"\017\000\000 " # Uses: 34268
"\375\320" # Uses: 34181
"\001\000\000v" # Uses: 33906
"\200\377\377\377\377\377\377\370" # Uses: 33929
"\001\000\000\006" # Uses: 34081
"\001\000\000\023" # Uses: 33718
"\011\000\000\000\000\000\000\000" # Uses: 33797
"\002\000\000\000\000\000\000\000" # Uses: 33528
"\000\023" # Uses: 34014
"\377\377\377\377\377\377\377\013" # Uses: 33686
"\377\177" # Uses: 33654
"\000\010" # Uses: 34038
"\001\000\000\000\000\000\000\003" # Uses: 33616
"\001\200" # Uses: 33794
"\377\377\377\377\377\377\377\002" # Uses: 33228
"D\000" # Uses: 33755
"\377\377\377\377\377\377\377\007" # Uses: 33359
"\376\377\000\000" # Uses: 33225
"\001\000\375\320" # Uses: 32914
"\024\000\000\000" # Uses: 33178
"2\000\000\000\000\000\000\000" # Uses: 32614
"\321\000\000\000\000\000\000\000" # Uses: 32913
"\001\000\000\000\000\000\001v" # Uses: 32831
"\227\377" # Uses: 33189
"\377\377\377\377\377\377\377\376" # Uses: 32600
"\177\000\000\000\000\000\000\000" # Uses: 31994
"\020\000\000\000\000\000\000\000" # Uses: 32088
"\001\000\000\000\000\000\000\320" # Uses: 32050
"\016\000\000\300" # Uses: 31789
"\001\000\000\000\000\000\000\035" # Uses: 30589
"H\000\000\000" # Uses: 31033
"\001\202" # Uses: 30707
" \000\000\021" # Uses: 30004
"\001\000\000\000" # Uses: 29717
"\025\000" # Uses: 28929
"\317\375" # Uses: 28993
"\017\000\000\000" # Uses: 28878
"\021\000\000 " # Uses: 27289
"\0043333333" # Uses: 26513
"\377\377\377\323" # Uses: 25817
"F\000\000\000" # Uses: 22153
"\377\377\377u" # Uses: 21249
"\236\000\000\000" # Uses: 18433
"\001\000\000e" # Uses: 18402
"\000\000\000\000\000\000\001L" # Uses: 14158
"\001\000\000\000\000\000\000\010" # Uses: 13266
"&\000\000\000\000\000\000\000" # Uses: 13355
"\031\000\000\000\000\000\000\000" # Uses: 12669
"\200\000" # Uses: 12715
"\001\000\000h" # Uses: 11966
"O\000\000\000" # Uses: 11154
"\000\000" # Uses: 11070
"\377\377\377\377\377\377\377." # Uses: 10553
"\000\000\000\000\000\000\000\004" # Uses: 10578
"\201\000" # Uses: 8623
###### End of recommended dictionary. ######
Done 25245334 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.1HetUwPTx1 corpus/parse_name`
```

