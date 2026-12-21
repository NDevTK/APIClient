# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: c9290ae8e59ffd77dd4401384f28d8625b6b783c
run: https://github.com/NDevTK/APIClient/actions/runs/50914926945 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 17
```
  Downloaded rustix v1.1.4
  Downloaded clap_builder v4.6.0
  Downloaded clap_derive v4.6.1
  Downloaded serde_core v1.0.228
  Downloaded serde_spanned v1.1.1
  Downloaded anstyle v1.0.14
  Downloaded toml_parser v1.1.2+spec-1.1.0
  Downloaded crossbeam-deque v0.8.6
  Downloaded once_cell v1.21.4
  Downloaded anyhow v1.0.102
  Downloaded fastrand v2.4.1
  Downloaded winnow v1.0.3
  Downloaded syn v2.0.117
  Downloaded libc v0.2.186
  Downloaded linux-raw-sys v0.12.1
  Downloaded crossbeam-epoch v0.9.18
  Downloaded cargo-platform v0.3.3
  Downloaded crossbeam-utils v0.8.21
  Downloaded hashbrown v0.17.1
  Downloaded thiserror v2.0.18
  Downloaded semver v1.0.28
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
   Compiling getrandom v0.4.2
   Compiling anstyle-query v1.1.5
   Compiling thiserror v2.0.18
   Compiling anstyle v1.0.14
   Compiling rayon-core v1.13.0
   Compiling rustix v1.1.4
   Compiling serde v1.0.228
   Compiling camino v1.2.2
   Compiling is_terminal_polyfill v1.70.2
   Compiling colorchoice v1.0.5
   Compiling serde_json v1.0.150
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling strsim v0.11.1
   Compiling memchr v2.8.0
   Compiling itoa v1.0.18
   Compiling clap_lex v1.1.0
   Compiling current_platform v0.2.0
   Compiling cfg-if v1.0.4
   Compiling anyhow v1.0.102
   Compiling winnow v1.0.3
   Compiling linux-raw-sys v0.12.1
   Compiling bitflags v2.11.1
   Compiling heck v0.5.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling clap_builder v4.6.0
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling either v1.16.0
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling tempfile v3.27.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 15.85s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.oXtt6jq2dB corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 195
```
"\000\000\000\017" # Uses: 288
"\001\002" # Uses: 276
"\000\000\000\000\000\000\000\004" # Uses: 260
"\001\000\000\000\000\000\002\206" # Uses: 244
"\020\000\000\000" # Uses: 237
"\002\320" # Uses: 254
"@\002" # Uses: 269
"\214\000\000\000\000\000\000\000" # Uses: 285
"\334\020\000\000" # Uses: 232
"\003\000" # Uses: 258
"\317\002\000\000\000\000\000\000" # Uses: 235
"\000\000\000\000\000\000\000\267" # Uses: 237
"\300\000\000\000" # Uses: 245
"\001\000\000\000\000\000\000\001" # Uses: 244
"\377\377\377\016" # Uses: 222
"\377\377\377\377\377\377\377/" # Uses: 244
"\377\006" # Uses: 187
"\000\000\000\030" # Uses: 233
"9H\004\000" # Uses: 239
"\036\377\377\377\377\377\377\377" # Uses: 168
"\362\004\000\000" # Uses: 200
"\377?" # Uses: 187
"#\001" # Uses: 189
"!\000\000\000" # Uses: 191
"\001\000\000\000\000\000\006\036" # Uses: 168
"\004\354" # Uses: 167
"L\001\000\000\000\000\000\000" # Uses: 183
"\001\000\000\000\000\000\000\030" # Uses: 145
"\022\000\000\000" # Uses: 143
"u\260" # Uses: 156
"\000\000\000\363" # Uses: 128
"\000\001\000\000" # Uses: 117
"\377\377\377\377\377\377\377\007" # Uses: 142
"\376\377\377\377\377\377\377\377" # Uses: 133
"\377\377\000\235" # Uses: 120
"9\004\000\000\000\000\000\000" # Uses: 122
"\001\013" # Uses: 121
"\001\000\000\003" # Uses: 102
"\000\015" # Uses: 105
"\020\000" # Uses: 101
"\001\000\000\031" # Uses: 93
"\000\000\000\004" # Uses: 103
"\000\000\002\320" # Uses: 83
"\021\000" # Uses: 83
"\005\000\000\000\000\000\000\000" # Uses: 87
"\001\000\000h" # Uses: 93
"\015\014\000\000\000\000\000\000" # Uses: 74
"\377\377\377\013" # Uses: 80
"\007\000\000\000" # Uses: 72
"\377\377" # Uses: 73
"\006\000\000\000" # Uses: 74
"\377\377\377\214" # Uses: 72
"\267\006\000\000" # Uses: 79
"\272\001\000\000" # Uses: 65
"\000\000\000\000\000\000\005\025" # Uses: 73
"\035\000\000\000" # Uses: 64
"\360\377\377\377" # Uses: 71
"\006\000" # Uses: 74
"\000\000\000\020" # Uses: 64
"\000\000\000\025" # Uses: 52
"\002\000" # Uses: 56
"\004\000\000\000\000\000\000\000" # Uses: 45
"\377\010" # Uses: 35
"\011\000\000\000" # Uses: 49
"\000\000\000\000\000\000\000\020" # Uses: 43
"\003\377\377\377\377\377\377\377" # Uses: 34
"\017\000\000\000\000\000\000\000" # Uses: 29
"\012\000\000\000" # Uses: 19
"\0158\000\000\000\000\000\000" # Uses: 26
"&\000\000\000\000\000\000\000" # Uses: 24
"\363\000\000\000\000\000\000\000" # Uses: 19
"\000\000\000\000\000\000\002 " # Uses: 21
"\023\000\000\000" # Uses: 7
"\000\000\000\000\000\000\000D" # Uses: 6
"\030\003" # Uses: 4
"\001\007" # Uses: 1
"\000\000\000\002" # Uses: 2
"\377\377\377\377\377\377\000\000" # Uses: 0
###### End of recommended dictionary. ######
Done 755463 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.oXtt6jq2dB corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.5EpSWUn84Y corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\001" # Uses: 1814
"\376\377\377\374" # Uses: 1771
"\377\377\377\377\377\377\377\020" # Uses: 1726
"U\035\031" # Uses: 1742
"VUUUUUU\001" # Uses: 1670
"\376\377\377\377\377\377\377\007" # Uses: 1650
"\000\000\000\020" # Uses: 1696
"\020\000\000\000" # Uses: 1710
"\000\000\000\002" # Uses: 1658
"\001\000\000\000\000\000\000\010" # Uses: 1717
"\000\000\000\000\000\000\000\020" # Uses: 1668
"\001\000\000\000\000\000\000\024" # Uses: 1632
"\376\377\377\364" # Uses: 1642
"\201\000" # Uses: 1535
"\000\000\000\000\000\000\000\011" # Uses: 1651
"\377\377\377\377\377\377\377\025" # Uses: 1658
"\001\000\000\000\000\000\000\011" # Uses: 1546
"\257\233:p\206E\010\255\002\315\374\375FH\202}[c1\333" # Uses: 1490
"\001\000\000\000\000\000\000\020" # Uses: 1596
"\374\377\377\377" # Uses: 1595
"U\035\371" # Uses: 1479
"\000\000\000\000\000\000\222\313" # Uses: 1482
"l\270\376\246tD\227p\355\376\313$8\220*\251aH\373\353" # Uses: 1473
"\001\031" # Uses: 1506
"\000\000\000\000\000\000\000\200" # Uses: 1508
"\003\000\000\000\000\000\000\000" # Uses: 1539
"\007\000" # Uses: 1486
"+\000" # Uses: 1511
"\007\000\000\000" # Uses: 1459
"\023\000\000\200" # Uses: 1451
"\377\357\360\360\360\360\360\362" # Uses: 1324
"\377\377\377&" # Uses: 1410
"\006\377\377\377\377\377\377\377" # Uses: 1364
"\000\017" # Uses: 1382
"\011\000" # Uses: 1438
"\000\000\000\004" # Uses: 1345
"\321/\001\000\000\000\000\000" # Uses: 1348
"\022\000" # Uses: 1303
"\377\007" # Uses: 1333
"\375\377\377\377" # Uses: 1278
"\002\000\000\000" # Uses: 1138
"\020\000\000\000\000\000\000\000" # Uses: 1183
"\377\377\377\020" # Uses: 1138
"\001\000\000\011" # Uses: 1127
"\377\377\377\377\377\377\377\351" # Uses: 1091
"&\000" # Uses: 1148
"\000\005" # Uses: 1068
"\340\000\000\013" # Uses: 1080
"\377\377\377\004" # Uses: 1057
"\024\000" # Uses: 1081
"+(\001" # Uses: 1033
"\020\000" # Uses: 1014
"\002UUUUUUU" # Uses: 864
"\000\006" # Uses: 861
"\177\000\000\032" # Uses: 901
"\377\377\377\377\377\377\377\177" # Uses: 902
"1\0170\015\006\003U\004\003\014\006targ" # Uses: 738
"2\004\000\000\000\000\000\000" # Uses: 722
"\023\001\000\000\000\000\000\000" # Uses: 706
"\000\000\0110" # Uses: 561
"\200\000\000\000" # Uses: 613
"\003x" # Uses: 636
"\021\000" # Uses: 567
"\027\000\000\200" # Uses: 530
"\000\000\000\000\000\000\002\210" # Uses: 548
"\000\001\000\000\000\000\000\000" # Uses: 530
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \221\232\0329\376\273A\351\365\264\272*n\226\332\327\000x\013(\012g\266y\243~\255*\267\\5\317" # Uses: 508
"\252\252\252\252\252\252\252\002" # Uses: 509
"\001\000\000\000\000\000\000\006" # Uses: 489
"0\011" # Uses: 390
"\001\000\000\000\000\000\000\035" # Uses: 370
"\013\000\000\000" # Uses: 333
"U\035'" # Uses: 284
"\377\377\377\370" # Uses: 298
"\351\000\000\000\000\000\000\000" # Uses: 244
"\020'\000\000\000\000\000\000" # Uses: 150
"(\000" # Uses: 74
"\032\000\000\000\000\000\000\000" # Uses: 79
###### End of recommended dictionary. ######
Done 4944386 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.5EpSWUn84Y corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.5QXchdxOfX corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#59489151	REDUCE cov: 447 ft: 916 corp: 245/8728b lim: 4096 exec/s: 646621 rss: 42Mb L: 51/133 MS: 4 ChangeASCIIInt-ChangeBit-CrossOver-EraseBytes-
#59656672	REDUCE cov: 447 ft: 940 corp: 246/8778b lim: 4096 exec/s: 648442 rss: 42Mb L: 50/133 MS: 1 EraseBytes-
#60446320	REDUCE cov: 447 ft: 940 corp: 246/8774b lim: 4096 exec/s: 643045 rss: 42Mb L: 15/133 MS: 3 ChangeASCIIInt-EraseBytes-ChangeBinInt-
#60527801	REDUCE cov: 447 ft: 940 corp: 246/8772b lim: 4096 exec/s: 643912 rss: 42Mb L: 13/133 MS: 1 EraseBytes-
#60646762	REDUCE cov: 447 ft: 940 corp: 246/8771b lim: 4096 exec/s: 645178 rss: 42Mb L: 12/133 MS: 1 EraseBytes-
#60928136	REDUCE cov: 447 ft: 940 corp: 246/8759b lim: 4096 exec/s: 648171 rss: 42Mb L: 13/133 MS: 4 EraseBytes-ChangeASCIIInt-CrossOver-ChangeBit-
#61825177	NEW    cov: 447 ft: 946 corp: 247/8781b lim: 4096 exec/s: 644012 rss: 42Mb L: 22/133 MS: 1 CrossOver-
#61890634	REDUCE cov: 447 ft: 946 corp: 247/8779b lim: 4096 exec/s: 644694 rss: 42Mb L: 17/133 MS: 2 EraseBytes-ChangeBinInt-
#64134028	NEW    cov: 447 ft: 957 corp: 248/8805b lim: 4096 exec/s: 647818 rss: 42Mb L: 26/133 MS: 4 CrossOver-ChangeByte-ChangeByte-EraseBytes-
#65250385	REDUCE cov: 447 ft: 957 corp: 248/8804b lim: 4096 exec/s: 646043 rss: 42Mb L: 7/133 MS: 2 EraseBytes-ChangeByte-
#65700806	NEW    cov: 447 ft: 958 corp: 249/8899b lim: 4096 exec/s: 644125 rss: 42Mb L: 95/133 MS: 1 PersAutoDict- DE: "\000\000\000\000"-
#65726617	NEW    cov: 447 ft: 960 corp: 250/8994b lim: 4096 exec/s: 644378 rss: 42Mb L: 95/133 MS: 1 ChangeBinInt-
#67108864	pulse  cov: 447 ft: 960 corp: 250/8994b lim: 4096 exec/s: 645277 rss: 42Mb
#68155160	REDUCE cov: 447 ft: 960 corp: 250/8986b lim: 4096 exec/s: 642973 rss: 42Mb L: 36/133 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#68536280	REDUCE cov: 447 ft: 960 corp: 250/8985b lim: 4096 exec/s: 646568 rss: 42Mb L: 3/133 MS: 5 EraseBytes-ShuffleBytes-CrossOver-CopyPart-ChangeBinInt-
#68698841	REDUCE cov: 447 ft: 960 corp: 250/8984b lim: 4096 exec/s: 648102 rss: 42Mb L: 54/133 MS: 1 EraseBytes-
#70213133	REDUCE cov: 447 ft: 960 corp: 250/8977b lim: 4096 exec/s: 644157 rss: 42Mb L: 22/133 MS: 2 EraseBytes-ShuffleBytes-
#70441314	REDUCE cov: 447 ft: 960 corp: 250/8966b lim: 4096 exec/s: 646250 rss: 42Mb L: 11/133 MS: 1 EraseBytes-
#70606774	REDUCE cov: 447 ft: 960 corp: 250/8964b lim: 4096 exec/s: 647768 rss: 42Mb L: 9/133 MS: 5 ShuffleBytes-CopyPart-ChangeBinInt-ChangeBinInt-EraseBytes-
#71296472	REDUCE cov: 447 ft: 960 corp: 250/8962b lim: 4096 exec/s: 648149 rss: 42Mb L: 20/133 MS: 3 CopyPart-ChangeByte-EraseBytes-
#72011502	REDUCE cov: 447 ft: 960 corp: 250/8959b lim: 4096 exec/s: 642959 rss: 42Mb L: 6/133 MS: 5 ChangeByte-CrossOver-ChangeASCIIInt-CopyPart-EraseBytes-
#72525604	REDUCE cov: 447 ft: 960 corp: 250/8958b lim: 4096 exec/s: 647550 rss: 42Mb L: 5/133 MS: 2 ChangeBinInt-EraseBytes-
#73039404	REDUCE cov: 447 ft: 960 corp: 250/8954b lim: 4096 exec/s: 646366 rss: 42Mb L: 42/133 MS: 5 ChangeASCIIInt-PersAutoDict-ChangeASCIIInt-CrossOver-EraseBytes- DE: " \000\000\021"-
#74951695	REDUCE cov: 447 ft: 960 corp: 250/8952b lim: 4096 exec/s: 646135 rss: 42Mb L: 4/133 MS: 1 EraseBytes-
#75938208	REDUCE cov: 447 ft: 960 corp: 250/8944b lim: 4096 exec/s: 643544 rss: 42Mb L: 34/133 MS: 3 CopyPart-ChangeByte-EraseBytes-
#76645799	REDUCE cov: 447 ft: 960 corp: 250/8935b lim: 4096 exec/s: 644082 rss: 42Mb L: 25/133 MS: 1 EraseBytes-
#77205524	REDUCE cov: 447 ft: 960 corp: 250/8932b lim: 4096 exec/s: 643379 rss: 42Mb L: 22/133 MS: 5 CMP-ShuffleBytes-InsertByte-CopyPart-EraseBytes- DE: "\001\000\000\000"-
#77734029	DONE   cov: 447 ft: 960 corp: 250/8932b lim: 4096 exec/s: 642429 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\004" # Uses: 136502
"\032\000" # Uses: 146000
"6\000\000\000\000\000\000\000" # Uses: 136200
"\337\000\000\032" # Uses: 143552
"\377\377\377\377\377\377\377\377" # Uses: 137162
"\001UUUUUUU" # Uses: 136936
"\377\377\377\005" # Uses: 143947
"\000\000\000\010" # Uses: 144425
"*/" # Uses: 146235
"\001\000\000\000\000\000\000\000" # Uses: 137002
"^\000\000\000\000\000\000\000" # Uses: 136397
">\000\000\000\000\000\000\000" # Uses: 136621
"*\003" # Uses: 145809
"\000\000\000\000" # Uses: 143402
"\377\377\377\377\377\377\377U" # Uses: 136900
"\007\000" # Uses: 144822
"\177\000\000\016" # Uses: 143730
"\011\000\000\000\000\000\000\000" # Uses: 136575
"\001\000\000\000\000\000\0001" # Uses: 136723
"\001\003" # Uses: 145381
"\001\000\000\000" # Uses: 143948
"*(" # Uses: 146018
"\377\377\377\377\377\377\377H" # Uses: 136421
"*\000" # Uses: 145273
"\207\202\000\000\000\000\000\000" # Uses: 136864
" \000\000\021" # Uses: 143258
"\001\000\000\000\000\000\000\010" # Uses: 136731
"*\004" # Uses: 144710
"\377\377\377\377\377\377\377\001" # Uses: 136451
"\001\000\000\000\000\000\000X" # Uses: 136784
"\002\004" # Uses: 145964
"\201\000\000\013" # Uses: 143939
"\007\000\000\000" # Uses: 143234
"\000\000" # Uses: 144981
"\000\000\000\000\000\000\000\000" # Uses: 135368
"\010\000\000\000\000\000\000\000" # Uses: 135475
"\004\000\000\000\000\000\000\000" # Uses: 135357
"\377\377\377\325" # Uses: 142439
"\025\000\000\340" # Uses: 141159
"*\010" # Uses: 141065
"\000\000\000\006" # Uses: 131890
"\377\377\377\377" # Uses: 128880
"\003\000\000\000\000\000\000\000" # Uses: 121317
"\000\000\000\000\000\000\000\027" # Uses: 121757
"*0" # Uses: 125640
"!\000\000\020" # Uses: 109536
"\006\000\000\000" # Uses: 106711
"\017\000" # Uses: 94842
"4\014" # Uses: 44863
###### End of recommended dictionary. ######
Done 77734029 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.5QXchdxOfX corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.ksNGUIMCbS corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"V\000\000\000\000\000\000\000" # Uses: 6807
"\000\000\000\000\000\000\000\005" # Uses: 6802
"\000\000\000\000\000\000\000\010" # Uses: 6723
"1\0350\033\006\003U\004\003\014\024test intermediate c\366" # Uses: 6842
"\255\035\034" # Uses: 6825
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 %\363E\342xP/\326y\241y+uy\276aD\037\250\265\361~\313\026^\3042\225rjx]" # Uses: 6800
"\023\000\000@" # Uses: 6797
"\377\377\377\377\377\377\377\003" # Uses: 6899
"1\0350\033\006\003U\004\003\014\024test intermed#ate ca" # Uses: 6888
"\377\377\377\377\377\377\377\010" # Uses: 6881
"\275\001\000\000" # Uses: 6717
"-\000\000\000\000\000\000\000" # Uses: 6940
"\000\000\000\000\000\000\001\337" # Uses: 6908
"\377\377\377\377\377\377\377\001" # Uses: 6683
"\000\000\000\377" # Uses: 6932
"\000\000\000\200" # Uses: 6771
" \000\000\020" # Uses: 6877
"\000\215" # Uses: 6825
"\001\000\000\000\000\000\000\322" # Uses: 6794
"\001\000\001\334" # Uses: 6762
"1\0350\033\006\003U\004\003\014\024test intevmediate ca" # Uses: 6744
"\000\000\000\000\000\000\000\001" # Uses: 6735
"\000\000\000\000\000\000\001\360" # Uses: 6743
"\377\377\377\377\377\377\001$" # Uses: 6700
"\001\000\000\000\000\000\000\001" # Uses: 6687
"\001\000\000\000\000\000\000\346" # Uses: 6562
"\004\000\000\000\000\000\000\000" # Uses: 6605
"\001\027" # Uses: 6649
"\021\000" # Uses: 6549
"\000\000\000\000\000\000\0020" # Uses: 6676
"\377\377\377\377\377\377\005:" # Uses: 6570
"U\035\034" # Uses: 6595
"1\0350\033\006\003U\004\003\014\024te\035t intermediate ca" # Uses: 6462
"\000\020" # Uses: 6332
"\200\000\000\006" # Uses: 6427
"\377\377\377\377\377\377\000o" # Uses: 6447
"1\0350\033\006\003U\004\003\014\024test interme\225iate ca" # Uses: 6192
"\377\377\377\177" # Uses: 6314
"\000\001\000\000\000\000\000\000" # Uses: 6267
"\377\377\377\001" # Uses: 6312
"L\035\037" # Uses: 6158
"\367C\004\000\000\000\000\000" # Uses: 6054
"\022\000\000\000" # Uses: 6216
"http://example.com/foo.crl" # Uses: 5995
"U\035\366" # Uses: 6250
"\377\200" # Uses: 6096
"\002\000\000\000\000\000\000\000" # Uses: 6098
"\001\013" # Uses: 6145
"\340\001\000\000\000\000\000\000" # Uses: 5958
"\000\000\000\000\000\000\000a" # Uses: 5871
"\020\000\000\000\000\000\000\000" # Uses: 5945
"?\000\000\014" # Uses: 5785
"\377\377\377\326" # Uses: 5648
"\000\000\000@" # Uses: 5632
"\015\000" # Uses: 5421
"\377\377\377\377\377\377\377\203" # Uses: 5290
"\000\021" # Uses: 5037
"A\035\037" # Uses: 4967
"\001\316" # Uses: 4814
"\001\000\000\000\000\000\000\023" # Uses: 4740
"\017\000\000\000\000\000\000\000" # Uses: 4272
"\350\000\000\000\000\000\000\000" # Uses: 3996
"\000\201" # Uses: 4021
"-\035\017" # Uses: 3496
"\240\000\000\032" # Uses: 3622
"\201\000\000\006" # Uses: 3467
"\352\000\000\000\000\000\000\000" # Uses: 3426
"\317\000\000\000" # Uses: 3039
" \000\000\000\000\000\000\000" # Uses: 2889
"\313\001\000\000" # Uses: 2631
"\000\000\000\361" # Uses: 2442
"1\0350\033\006\003U\004\003\014\024test interme\010\000\000\000\000\000\000\000" # Uses: 2372
"\027\000\000 " # Uses: 2097
"\021\000\000\000\000\000\000\000" # Uses: 1699
"\375\320" # Uses: 1399
"\001\005" # Uses: 1221
"\360\001\000\000\000\000\000\000" # Uses: 1200
"\377\377\377\377\377\377\377\373" # Uses: 860
###### End of recommended dictionary. ######
Done 12786584 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.ksNGUIMCbS corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.Hbl7o5Lk7F corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\366" # Uses: 9357
"\377\377\377\377\377\377\377\005" # Uses: 9314
"\007\000\000\000" # Uses: 9444
"Conte,ntType" # Uses: 9288
"\377\377\377\377\377\377\377\353" # Uses: 9211
"S\012: 0, FF" # Uses: 9188
"on\000\000\000\000\000\000" # Uses: 9118
"\001\000\000\000\177\377\377\377" # Uses: 8859
"\010\254\270\034,*\000\000" # Uses: 8836
"\015\000\000\000\000\000\000\000" # Uses: 8767
"\377\377\377\377\377\377\000H" # Uses: 8704
"\000\012" # Uses: 8712
"\002\251_CC\020\031\351\334\"_\005\364\0313\001\220\336\264\243\361\206\234\252\311\204+@=\313\356w" # Uses: 8652
"Content" # Uses: 8703
"VersioFFFFFFFFFFFF" # Uses: 8502
"\026\000\000\000\000\000\000\000" # Uses: 8520
"Conte" # Uses: 8322
"\001\000\000\000\000\000\007c" # Uses: 8465
"\210\000\000\000" # Uses: 8307
"\001\011" # Uses: 8258
"CnotentTy" # Uses: 8099
"\377\377\377\377\377\377\377\010" # Uses: 8239
"VersioFFFFFFFFFFFFFFFFFDn" # Uses: 7986
"\206@\226>\000\000\000\000" # Uses: 7873
"\352\207\364b\336\357\377\275wu\252*K~\017\313\221\302.\356m\366\236\331\001\000\314\307;1\024v" # Uses: 7888
"\376\377\377\377" # Uses: 7884
"\000\000\000\000\000\000\000F" # Uses: 7774
"\001\000\000\000\000\000\000\030" # Uses: 7664
"\004\000" # Uses: 7371
"BlockedSPKI" # Uses: 7485
"\362\377\377\377" # Uses: 7127
"\356\377\377\377" # Uses: 6731
"\002\000" # Uses: 6418
"\374\377\377\377" # Uses: 6507
"6\316u\355\352\200o\011\205\024V\203)NT\333\337\360/\310!\207\014\365\006z0\215\025\004\276:" # Uses: 6308
"\000\000\000\360" # Uses: 6289
"Do\000\000\000\000\000\000" # Uses: 6345
"\000\000\000\000\000\000\000\223" # Uses: 6086
"\372\377\377\377" # Uses: 6011
"\000\022" # Uses: 5930
"VersioedSu" # Uses: 5875
"\367\377\377\377" # Uses: 5899
"\000\002" # Uses: 5747
"\377\377\377\377\377\377\000\244" # Uses: 5696
"\000\007" # Uses: 5443
"\377\377\377\377\377\377\377(" # Uses: 5229
"T\000\000\000\000\000\000\000" # Uses: 5484
"\300\000\000\000\000\000\000\000" # Uses: 5181
"\026\000" # Uses: 5096
"\004\000\000\000\000\000\000\000" # Uses: 5013
"VeIs" # Uses: 4818
"\377\377\377\000" # Uses: 4683
"\003\000\000\000\000\000\000\000" # Uses: 4596
"\001\000\000\000\000\000\001&" # Uses: 4642
"Blke_od2PKIi" # Uses: 4565
"\001\000\000\000\000\000\000\032" # Uses: 4538
"\001\000\016\357" # Uses: 4572
"7\000\000\000\000\000\000\000" # Uses: 4559
"\001\000\000\000\000\000\001," # Uses: 4392
"\012\000\000\000\000\000\000\000" # Uses: 4336
"n\000" # Uses: 4413
"3\000\000\000\000\000\000\000" # Uses: 4269
"\371\377\377\377" # Uses: 3609
"LimitedSu" # Uses: 3628
"\377\377\377\377\377\377\377\205" # Uses: 3379
"\027\000\000\000" # Uses: 3417
"N}mParents" # Uses: 2972
"\005\000\000\000\000\000\000\000" # Uses: 2538
"\001\000\000\000\000\000\000\275" # Uses: 2036
"NumPa`e" # Uses: 1723
"U\000\000\000" # Uses: 1630
"LteDlaSPK" # Uses: 1394
"\035\000\000\000\000\000\000\000" # Uses: 1460
"l\000" # Uses: 1101
"\025\000\000\000" # Uses: 569
"\001\000\000\000\000\000\000\236" # Uses: 290
"Versin" # Uses: 79
"\001\000\000\000\000\000\000\005" # Uses: 52
###### End of recommended dictionary. ######
Done 22518098 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.Hbl7o5Lk7F corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.dkUmLMvZvW corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\003\000\000" # Uses: 3047
"\000\000\000\000\000\000\000\012" # Uses: 2972
"\377\3775+" # Uses: 3052
"H\000\000\000\000\000\000\000" # Uses: 2926
"0\000\000\000\000\000\000\000" # Uses: 2848
"\001\000\375\320" # Uses: 3019
"\321\375\000\000" # Uses: 2992
"\001'" # Uses: 3065
"\003\003\000\000" # Uses: 2848
"\015\000\000\300" # Uses: 2940
"\000\000\000\000\000\000\0000" # Uses: 2797
"\317\375\000\000" # Uses: 2943
"\000\000\000\000\000\000\0003" # Uses: 2803
"3\000\000\000\000\000\000\000" # Uses: 2866
"\002\000\000\000\000\000\000\000" # Uses: 2637
"1%" # Uses: 2788
"\001\000\000\000\000\000\000\010" # Uses: 2782
"\015\000" # Uses: 2774
"\377\377\377\377\377\377\377\025" # Uses: 2721
"\031\000\000\200" # Uses: 2657
"\034\000\000\000\000\000\000\000" # Uses: 2575
"\000\00002" # Uses: 2615
">\002\000\000" # Uses: 2558
"\001\000\003\002" # Uses: 2554
"\000\000\201\001" # Uses: 2706
"\002\002\000\000" # Uses: 2546
"\001\000\000\000\000\000\000\000" # Uses: 2443
"\001\000\000\000\000\000\000\004" # Uses: 2354
"]\020" # Uses: 2426
"\000\00005" # Uses: 2389
"\377\376" # Uses: 2270
"\001\000\000\001" # Uses: 2267
"Z\010" # Uses: 2302
"\177\000\000\000" # Uses: 2214
"(\000\000\000\000\000\000\000" # Uses: 2300
"\016(\000\000" # Uses: 2073
"\001\000\000\000\000\000\0000" # Uses: 2082
"\000\000\000\000\000\000\000\011" # Uses: 1938
"\377\377\000\000" # Uses: 2033
"\001\000\000\000\000\000\000%" # Uses: 2043
"\200\000" # Uses: 1824
"\001\0001\033" # Uses: 1802
"\001\000\002\002" # Uses: 1711
"\001\000\000%" # Uses: 1707
"\020\000" # Uses: 1547
"64" # Uses: 1528
"9\000\000\000\000\000\000\000" # Uses: 1417
"5\000\000\000\000\000\000\000" # Uses: 1299
"\000\000\000\000\000\000\000\005" # Uses: 1294
"\017\000\000\000\000\000\000\000" # Uses: 1310
"\017\000" # Uses: 1334
"JK" # Uses: 1259
"'(" # Uses: 1139
"\000\000\000\010" # Uses: 1115
"\022\000\000\000" # Uses: 1112
"\360\375\000\000" # Uses: 997
"72" # Uses: 1006
"\374\320" # Uses: 1021
"\0261" # Uses: 927
"\377\377\027\017" # Uses: 841
"\000\000\000\000\000\000\000\020" # Uses: 802
"\321\375" # Uses: 730
"\000\000\000\000\000\000\000b" # Uses: 651
"\001\000\000\000\000\000\000\324" # Uses: 695
"\034\000\000\000" # Uses: 642
"\377\377\374\320" # Uses: 485
"\010\000\000\000\000\000\000\000" # Uses: 477
"\0100\000\000" # Uses: 421
"\000\000\011\373" # Uses: 471
"\001\000\0172" # Uses: 432
"\377\006" # Uses: 389
"$(" # Uses: 377
"\000\000\000\000\000\000\000\001" # Uses: 338
"\"\015\000\000" # Uses: 227
"\000\000\000\000\000\000\000\024" # Uses: 122
"~\377\377\377\377\377\377\377" # Uses: 107
"\377\377\376\376" # Uses: 38
"\377\377\377\377\377\377\377&" # Uses: 27
###### End of recommended dictionary. ######
Done 5602166 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.dkUmLMvZvW corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.AdebXXN3IV corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 71
```
#1997205	NEW    cov: 2117 ft: 13732 corp: 3302/447Kb lim: 648 exec/s: 28531 rss: 43Mb L: 536/622 MS: 3 ChangeByte-ChangeASCIIInt-CopyPart-
#1997422	REDUCE cov: 2117 ft: 13732 corp: 3302/447Kb lim: 648 exec/s: 28534 rss: 43Mb L: 226/622 MS: 2 PersAutoDict-EraseBytes- DE: "B\000"-
#1997433	REDUCE cov: 2117 ft: 13732 corp: 3302/447Kb lim: 648 exec/s: 28534 rss: 43Mb L: 13/622 MS: 1 EraseBytes-
#1997554	REDUCE cov: 2117 ft: 13732 corp: 3302/447Kb lim: 648 exec/s: 28536 rss: 43Mb L: 148/622 MS: 1 EraseBytes-
#1997722	REDUCE cov: 2117 ft: 13732 corp: 3302/447Kb lim: 648 exec/s: 28538 rss: 43Mb L: 28/622 MS: 3 InsertByte-ChangeBinInt-EraseBytes-
#1998006	REDUCE cov: 2117 ft: 13732 corp: 3302/447Kb lim: 648 exec/s: 28542 rss: 43Mb L: 47/622 MS: 4 CMP-ChangeASCIIInt-ChangeByte-EraseBytes- DE: "::"-
#1998027	NEW    cov: 2117 ft: 13733 corp: 3303/447Kb lim: 648 exec/s: 28543 rss: 43Mb L: 393/622 MS: 1 ChangeBit-
#1998412	REDUCE cov: 2117 ft: 13733 corp: 3303/447Kb lim: 648 exec/s: 28548 rss: 43Mb L: 322/622 MS: 5 ChangeASCIIInt-InsertByte-ChangeASCIIInt-ChangeByte-EraseBytes-
#1998788	REDUCE cov: 2117 ft: 13733 corp: 3303/447Kb lim: 648 exec/s: 28554 rss: 43Mb L: 179/622 MS: 1 EraseBytes-
#1999170	REDUCE cov: 2117 ft: 13733 corp: 3303/447Kb lim: 648 exec/s: 28559 rss: 43Mb L: 121/622 MS: 2 ChangeASCIIInt-EraseBytes-
#1999491	REDUCE cov: 2117 ft: 13733 corp: 3303/447Kb lim: 648 exec/s: 28564 rss: 43Mb L: 55/622 MS: 1 EraseBytes-
#2000107	REDUCE cov: 2117 ft: 13733 corp: 3303/447Kb lim: 648 exec/s: 28572 rss: 43Mb L: 132/622 MS: 1 EraseBytes-
#2000135	REDUCE cov: 2117 ft: 13733 corp: 3303/447Kb lim: 648 exec/s: 28573 rss: 43Mb L: 269/622 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#2000197	NEW    cov: 2117 ft: 13740 corp: 3304/448Kb lim: 648 exec/s: 28574 rss: 43Mb L: 598/622 MS: 2 ChangeBinInt-CopyPart-
#2000558	REDUCE cov: 2117 ft: 13740 corp: 3304/448Kb lim: 648 exec/s: 28579 rss: 43Mb L: 49/622 MS: 1 EraseBytes-
#2000765	REDUCE cov: 2117 ft: 13740 corp: 3304/448Kb lim: 648 exec/s: 28582 rss: 43Mb L: 240/622 MS: 2 CMP-EraseBytes- DE: "- \377\377"-
#2000881	REDUCE cov: 2117 ft: 13740 corp: 3304/448Kb lim: 648 exec/s: 28584 rss: 43Mb L: 165/622 MS: 1 EraseBytes-
#2000882	REDUCE cov: 2117 ft: 13740 corp: 3304/448Kb lim: 648 exec/s: 28584 rss: 43Mb L: 45/622 MS: 1 EraseBytes-
#2000893	REDUCE cov: 2117 ft: 13740 corp: 3304/448Kb lim: 648 exec/s: 28584 rss: 43Mb L: 45/622 MS: 1 EraseBytes-
#2001251	NEW    cov: 2117 ft: 13743 corp: 3305/448Kb lim: 648 exec/s: 28589 rss: 43Mb L: 538/622 MS: 3 InsertRepeatedBytes-ChangeBit-CopyPart-
#2001322	REDUCE cov: 2117 ft: 13743 corp: 3305/448Kb lim: 648 exec/s: 28590 rss: 43Mb L: 312/622 MS: 1 EraseBytes-
#2001563	REDUCE cov: 2117 ft: 13743 corp: 3305/448Kb lim: 648 exec/s: 28593 rss: 43Mb L: 223/622 MS: 1 EraseBytes-
#2001784	NEW    cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28596 rss: 43Mb L: 507/622 MS: 1 CopyPart-
#2001880	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28598 rss: 43Mb L: 25/622 MS: 1 EraseBytes-
#2002067	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28600 rss: 43Mb L: 52/622 MS: 2 InsertByte-EraseBytes-
#2002073	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28601 rss: 43Mb L: 22/622 MS: 1 EraseBytes-
#2002114	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28601 rss: 43Mb L: 80/622 MS: 1 EraseBytes-
#2002337	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28604 rss: 43Mb L: 275/622 MS: 3 CopyPart-ChangeBinInt-EraseBytes-
#2002343	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28604 rss: 43Mb L: 73/622 MS: 1 EraseBytes-
#2002354	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28605 rss: 43Mb L: 11/622 MS: 1 EraseBytes-
#2002435	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28606 rss: 43Mb L: 35/622 MS: 1 EraseBytes-
#2002822	REDUCE cov: 2117 ft: 13750 corp: 3306/449Kb lim: 648 exec/s: 28611 rss: 43Mb L: 9/622 MS: 2 InsertByte-EraseBytes-
#2002988	NEW    cov: 2118 ft: 13754 corp: 3307/449Kb lim: 648 exec/s: 28614 rss: 43Mb L: 600/622 MS: 1 CMP- DE: "lhos"-
#2003106	REDUCE cov: 2118 ft: 13754 corp: 3307/449Kb lim: 648 exec/s: 28615 rss: 43Mb L: 95/622 MS: 3 CMP-CMP-EraseBytes- DE: "\001\000\000\000\000\000\000\037"-"12"-
#2003248	REDUCE cov: 2118 ft: 13754 corp: 3307/449Kb lim: 648 exec/s: 28617 rss: 43Mb L: 297/622 MS: 2 CrossOver-EraseBytes-
#2003839	REDUCE cov: 2118 ft: 13754 corp: 3307/449Kb lim: 648 exec/s: 28626 rss: 43Mb L: 39/622 MS: 1 EraseBytes-
#2003846	REDUCE cov: 2118 ft: 13754 corp: 3307/449Kb lim: 648 exec/s: 28626 rss: 43Mb L: 42/622 MS: 2 ChangeASCIIInt-EraseBytes-
#2004037	REDUCE cov: 2118 ft: 13754 corp: 3307/449Kb lim: 648 exec/s: 28629 rss: 43Mb L: 141/622 MS: 1 EraseBytes-
#2004073	NEW    cov: 2118 ft: 13756 corp: 3308/450Kb lim: 648 exec/s: 28629 rss: 43Mb L: 615/622 MS: 1 ChangeASCIIInt-
#2004354	REDUCE cov: 2118 ft: 13756 corp: 3308/450Kb lim: 648 exec/s: 28633 rss: 43Mb L: 43/622 MS: 1 EraseBytes-
#2004860	REDUCE cov: 2118 ft: 13756 corp: 3308/450Kb lim: 648 exec/s: 28640 rss: 43Mb L: 123/622 MS: 1 EraseBytes-
#2004966	REDUCE cov: 2118 ft: 13756 corp: 3308/450Kb lim: 648 exec/s: 28642 rss: 43Mb L: 81/622 MS: 1 EraseBytes-
#2005003	REDUCE cov: 2118 ft: 13756 corp: 3308/450Kb lim: 648 exec/s: 28642 rss: 43Mb L: 62/622 MS: 2 ChangeBinInt-EraseBytes-
#2005200	REDUCE cov: 2118 ft: 13756 corp: 3308/450Kb lim: 648 exec/s: 28645 rss: 43Mb L: 81/622 MS: 2 CopyPart-EraseBytes-
#2005532	REDUCE cov: 2118 ft: 13756 corp: 3308/450Kb lim: 648 exec/s: 28246 rss: 43Mb L: 35/622 MS: 2 CMP-EraseBytes- DE: "10"-
#2005731	REDUCE cov: 2118 ft: 13757 corp: 3309/450Kb lim: 648 exec/s: 28249 rss: 43Mb L: 648/648 MS: 4 CopyPart-ChangeASCIIInt-ChangeByte-CopyPart-
#2006262	REDUCE cov: 2118 ft: 13757 corp: 3309/450Kb lim: 648 exec/s: 28257 rss: 43Mb L: 191/648 MS: 1 EraseBytes-
#2006498	REDUCE cov: 2118 ft: 13757 corp: 3309/450Kb lim: 648 exec/s: 28260 rss: 43Mb L: 203/648 MS: 1 EraseBytes-

thread '<unnamed>' (5237) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5237== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 1 InsertRepeatedBytes-; base unit: 74f40842170666da4252717b33922489f2882a83
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-4207ab0dcb753f1f904eb1097a2ae01f9c059e64

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-4207ab0dcb753f1f904eb1097a2ae01f9c059e64

Output of `std::fmt::Debug`:

	[49, 46, 53, 217, 136, 119, 119, 119, 119, 119, 119, 119, 119, 119, 49, 50, 55, 46, 97, 109, 112, 108, 117, 245, 52, 57, 46, 53, 32, 102, 31, 55, 53, 53, 48, 57, 53, 54, 10, 55, 49, 48, 44, 50, 46, 53, 46, 53, 32, 102, 46, 102, 195, 179, 195, 179, 46, 116, 101, 115, 116, 116, 101, 46, 48, 46, 120, 110, 45, 45, 102, 119, 54, 0, 0, 0, 0, 0, 0, 0, 113, 53, 113, 113, 113, 113, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 83, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 113, 113, 113, 113, 113, 113, 113, 113, 101, 113, 113, 45, 102, 119, 119, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 116, 116, 116, 116, 113, 113, 113, 113, 113, 113, 49, 113, 113, 113, 113, 113]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-4207ab0dcb753f1f904eb1097a2ae01f9c059e64

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-4207ab0dcb753f1f904eb1097a2ae01f9c059e64

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.AdebXXN3IV corpus/dns_hosts_parse`
```
reasons:
```
16965-#2006262	REDUCE cov: 2118 ft: 13757 corp: 3309/450Kb lim: 648 exec/s: 28257 rss: 43Mb L: 191/648 MS: 1 EraseBytes-
16966-#2006498	REDUCE cov: 2118 ft: 13757 corp: 3309/450Kb lim: 648 exec/s: 28260 rss: 43Mb L: 203/648 MS: 1 EraseBytes-
16967-
16968:thread '<unnamed>' (5237) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
16969-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
16970-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
16971-==5237== ERROR: libFuzzer: deadly signal
16972-NOTE: libFuzzer has rudimentary signal handlers.
16973-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
16974-SUMMARY: libFuzzer: deadly signal
16975-MS: 1 InsertRepeatedBytes-; base unit: 74f40842170666da4252717b33922489f2882a83
16976-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-4207ab0dcb753f1f904eb1097a2ae01f9c059e64
16977-
16978-────────────────────────────────────────────────────────────────────────────────
16979-
16980-Failing input:
16981-
16982-	artifacts/dns_hosts_parse/crash-4207ab0dcb753f1f904eb1097a2ae01f9c059e64
16983-
16984-Output of `std::fmt::Debug`:
16985-
16986-	[49, 46, 53, 217, 136, 119, 119, 119, 119, 119, 119, 119, 119, 119, 49, 50, 55, 46, 97, 109, 112, 108, 117, 245, 52, 57, 46, 53, 32, 102, 31, 55, 53, 53, 48, 57, 53, 54, 10, 55, 49, 48, 44, 50, 46, 53, 46, 53, 32, 102, 46, 102, 195, 179, 195, 179, 46, 116, 101, 115, 116, 116, 101, 46, 48, 46, 120, 110, 45, 45, 102, 119, 54, 0, 0, 0, 0, 0, 0, 0, 113, 53, 113, 113, 113, 113, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 83, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 113, 113, 113, 113, 113, 113, 113, 113, 101, 113, 113, 45, 102, 119, 119, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 113, 116, 116, 116, 116, 113, 113, 113, 113, 113, 113, 49, 113, 113, 113, 113, 113]
16987-
16988-Reproduce with:
16989-
16990-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-4207ab0dcb753f1f904eb1097a2ae01f9c059e64
16991-
16992-Minimize test case with:
16993-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.T1lnQ0A0x7 corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 122
```
#2038626	REDUCE cov: 44 ft: 64 corp: 25/587b lim: 4096 exec/s: 2038626 rss: 42Mb L: 26/107 MS: 5 ChangeByte-ShuffleBytes-ChangeBinInt-EraseBytes-CrossOver-
#2079398	REDUCE cov: 44 ft: 64 corp: 25/586b lim: 4096 exec/s: 2079398 rss: 42Mb L: 25/107 MS: 2 CrossOver-EraseBytes-
#2096801	REDUCE cov: 44 ft: 64 corp: 25/585b lim: 4096 exec/s: 2096801 rss: 42Mb L: 59/107 MS: 3 ShuffleBytes-EraseBytes-PersAutoDict- DE: "\001\000"-
#2134774	REDUCE cov: 44 ft: 64 corp: 25/584b lim: 4096 exec/s: 2134774 rss: 42Mb L: 58/107 MS: 3 CrossOver-ChangeBinInt-EraseBytes-
#2168846	REDUCE cov: 44 ft: 64 corp: 25/583b lim: 4096 exec/s: 2168846 rss: 42Mb L: 33/107 MS: 2 EraseBytes-CopyPart-
#2206018	REDUCE cov: 44 ft: 64 corp: 25/582b lim: 4096 exec/s: 2206018 rss: 42Mb L: 32/107 MS: 2 CopyPart-EraseBytes-
#2217574	REDUCE cov: 44 ft: 64 corp: 25/581b lim: 4096 exec/s: 2217574 rss: 42Mb L: 31/107 MS: 1 EraseBytes-
#2436396	REDUCE cov: 44 ft: 64 corp: 25/580b lim: 4096 exec/s: 2436396 rss: 42Mb L: 57/107 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#2491528	REDUCE cov: 44 ft: 64 corp: 25/579b lim: 4096 exec/s: 2491528 rss: 42Mb L: 56/107 MS: 2 ChangeBinInt-EraseBytes-
#2561641	REDUCE cov: 44 ft: 64 corp: 25/578b lim: 4096 exec/s: 2561641 rss: 42Mb L: 104/107 MS: 3 PersAutoDict-CrossOver-EraseBytes- DE: "\001\000\000\000"-
#2605648	REDUCE cov: 44 ft: 64 corp: 25/577b lim: 4096 exec/s: 2605648 rss: 42Mb L: 30/107 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#2657868	REDUCE cov: 44 ft: 64 corp: 25/576b lim: 4096 exec/s: 2657868 rss: 42Mb L: 29/107 MS: 5 InsertByte-CopyPart-ChangeByte-EraseBytes-EraseBytes-
#2950672	REDUCE cov: 44 ft: 64 corp: 25/574b lim: 4096 exec/s: 2950672 rss: 42Mb L: 102/107 MS: 4 EraseBytes-EraseBytes-CopyPart-CopyPart-
#2982135	REDUCE cov: 44 ft: 64 corp: 25/573b lim: 4096 exec/s: 2982135 rss: 42Mb L: 24/107 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#3353238	REDUCE cov: 44 ft: 64 corp: 25/571b lim: 4096 exec/s: 3353238 rss: 42Mb L: 100/107 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\001\000\000\000"-
#3503466	REDUCE cov: 44 ft: 64 corp: 25/569b lim: 4096 exec/s: 3503466 rss: 42Mb L: 105/105 MS: 3 CopyPart-EraseBytes-CrossOver-
#3577763	REDUCE cov: 44 ft: 64 corp: 25/568b lim: 4096 exec/s: 3577763 rss: 42Mb L: 23/105 MS: 2 EraseBytes-CrossOver-
#3927626	REDUCE cov: 44 ft: 64 corp: 25/566b lim: 4096 exec/s: 1963813 rss: 42Mb L: 103/103 MS: 5 ShuffleBytes-EraseBytes-InsertByte-ChangeBit-CrossOver-
#3956454	REDUCE cov: 44 ft: 64 corp: 25/565b lim: 4096 exec/s: 1978227 rss: 42Mb L: 55/103 MS: 3 EraseBytes-CopyPart-PersAutoDict- DE: "\001\000"-
#3977088	REDUCE cov: 44 ft: 64 corp: 25/564b lim: 4096 exec/s: 1988544 rss: 42Mb L: 102/102 MS: 4 ChangeBit-PersAutoDict-CopyPart-EraseBytes- DE: "\000\000\000\000"-
#4004144	REDUCE cov: 44 ft: 64 corp: 25/563b lim: 4096 exec/s: 2002072 rss: 42Mb L: 101/101 MS: 1 EraseBytes-
#4010062	REDUCE cov: 44 ft: 64 corp: 25/561b lim: 4096 exec/s: 2005031 rss: 42Mb L: 53/101 MS: 3 CopyPart-ChangeASCIIInt-EraseBytes-
#4033994	REDUCE cov: 44 ft: 64 corp: 25/559b lim: 4096 exec/s: 2016997 rss: 42Mb L: 99/100 MS: 2 EraseBytes-CopyPart-
#4034470	REDUCE cov: 44 ft: 64 corp: 25/556b lim: 4096 exec/s: 2017235 rss: 42Mb L: 96/100 MS: 1 EraseBytes-
#4087830	REDUCE cov: 44 ft: 64 corp: 25/555b lim: 4096 exec/s: 2043915 rss: 42Mb L: 17/100 MS: 5 ChangeBinInt-ChangeBit-CrossOver-EraseBytes-CrossOver-
#4130123	REDUCE cov: 44 ft: 64 corp: 25/554b lim: 4096 exec/s: 2065061 rss: 42Mb L: 95/100 MS: 3 EraseBytes-CMP-CrossOver- DE: "\001\000"-
#4144349	REDUCE cov: 44 ft: 64 corp: 25/552b lim: 4096 exec/s: 2072174 rss: 42Mb L: 93/100 MS: 1 EraseBytes-
#4194304	pulse  cov: 44 ft: 64 corp: 25/552b lim: 4096 exec/s: 2097152 rss: 42Mb
#4207372	REDUCE cov: 44 ft: 64 corp: 25/551b lim: 4096 exec/s: 2103686 rss: 42Mb L: 28/100 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\001\000"-
#4343600	REDUCE cov: 44 ft: 64 corp: 25/549b lim: 4096 exec/s: 2171800 rss: 42Mb L: 98/98 MS: 3 CrossOver-EraseBytes-InsertByte-
#4473258	REDUCE cov: 44 ft: 64 corp: 25/548b lim: 4096 exec/s: 2236629 rss: 42Mb L: 52/98 MS: 3 CopyPart-ChangeASCIIInt-EraseBytes-
#4888861	REDUCE cov: 44 ft: 64 corp: 25/547b lim: 4096 exec/s: 2444430 rss: 42Mb L: 51/98 MS: 3 CopyPart-ChangeASCIIInt-EraseBytes-
#4905685	REDUCE cov: 44 ft: 64 corp: 25/545b lim: 4096 exec/s: 2452842 rss: 42Mb L: 49/98 MS: 4 PersAutoDict-CopyPart-EraseBytes-CopyPart- DE: "\001\000\000\000"-
#4914246	REDUCE cov: 44 ft: 64 corp: 25/544b lim: 4096 exec/s: 2457123 rss: 42Mb L: 92/98 MS: 1 EraseBytes-
#5196365	REDUCE cov: 44 ft: 64 corp: 25/543b lim: 4096 exec/s: 2598182 rss: 42Mb L: 27/98 MS: 4 ChangeBit-ShuffleBytes-CopyPart-EraseBytes-
#5358009	REDUCE cov: 44 ft: 64 corp: 25/542b lim: 4096 exec/s: 2679004 rss: 42Mb L: 97/97 MS: 4 ChangeBinInt-ChangeByte-EraseBytes-CopyPart-
#5615415	REDUCE cov: 44 ft: 64 corp: 25/540b lim: 4096 exec/s: 2807707 rss: 42Mb L: 95/95 MS: 1 EraseBytes-
#6138273	REDUCE cov: 44 ft: 64 corp: 25/536b lim: 4096 exec/s: 2046091 rss: 42Mb L: 91/92 MS: 3 ChangeBit-CrossOver-EraseBytes-
#6159864	REDUCE cov: 44 ft: 64 corp: 25/535b lim: 4096 exec/s: 2053288 rss: 42Mb L: 90/92 MS: 1 EraseBytes-
#6167753	REDUCE cov: 44 ft: 64 corp: 25/533b lim: 4096 exec/s: 2055917 rss: 42Mb L: 88/92 MS: 4 EraseBytes-CopyPart-ShuffleBytes-PersAutoDict- DE: "\001\000"-
#6194915	REDUCE cov: 44 ft: 64 corp: 25/532b lim: 4096 exec/s: 2064971 rss: 42Mb L: 91/91 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#6201003	REDUCE cov: 44 ft: 64 corp: 25/531b lim: 4096 exec/s: 2067001 rss: 42Mb L: 90/90 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\001\000"-
#6433800	REDUCE cov: 44 ft: 64 corp: 25/530b lim: 4096 exec/s: 2144600 rss: 42Mb L: 89/89 MS: 2 ChangeBinInt-EraseBytes-
#6533665	REDUCE cov: 44 ft: 64 corp: 25/528b lim: 4096 exec/s: 2177888 rss: 42Mb L: 47/89 MS: 5 ShuffleBytes-ChangeBit-CrossOver-ShuffleBytes-EraseBytes-
#6557367	REDUCE cov: 44 ft: 64 corp: 25/527b lim: 4096 exec/s: 2185789 rss: 42Mb L: 88/88 MS: 2 ChangeBit-EraseBytes-
#6709869	REDUCE cov: 44 ft: 64 corp: 25/526b lim: 4096 exec/s: 2236623 rss: 42Mb L: 87/88 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#6907971	REDUCE cov: 44 ft: 64 corp: 25/525b lim: 4096 exec/s: 2302657 rss: 42Mb L: 19/88 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#7007780	REDUCE cov: 44 ft: 64 corp: 25/524b lim: 4096 exec/s: 2335926 rss: 42Mb L: 87/87 MS: 4 EraseBytes-ChangeByte-PersAutoDict-CrossOver- DE: "\001\000\000\000"-
#7053946	REDUCE cov: 44 ft: 64 corp: 25/521b lim: 4096 exec/s: 2351315 rss: 42Mb L: 84/87 MS: 1 EraseBytes-
#7107759	REDUCE cov: 44 ft: 64 corp: 25/519b lim: 4096 exec/s: 2369253 rss: 42Mb L: 82/87 MS: 3 CrossOver-ChangeASCIIInt-EraseBytes-
#7487793	REDUCE cov: 44 ft: 64 corp: 25/517b lim: 4096 exec/s: 2495931 rss: 42Mb L: 85/85 MS: 4 ChangeBinInt-EraseBytes-CopyPart-InsertByte-
#7785511	REDUCE cov: 44 ft: 64 corp: 25/516b lim: 4096 exec/s: 1946377 rss: 42Mb L: 46/85 MS: 3 InsertByte-CopyPart-EraseBytes-
#8219604	REDUCE cov: 44 ft: 64 corp: 25/515b lim: 4096 exec/s: 2054901 rss: 42Mb L: 84/84 MS: 3 CopyPart-CMP-EraseBytes- DE: "\001\000\000\000\000\000\000\225"-
#8388608	pulse  cov: 44 ft: 64 corp: 25/515b lim: 4096 exec/s: 2097152 rss: 42Mb
#9269236	REDUCE cov: 44 ft: 64 corp: 25/514b lim: 4096 exec/s: 2317309 rss: 42Mb L: 81/84 MS: 2 CopyPart-EraseBytes-
#9567203	REDUCE cov: 44 ft: 64 corp: 25/513b lim: 4096 exec/s: 2391800 rss: 42Mb L: 80/84 MS: 2 EraseBytes-CopyPart-
#9569010	REDUCE cov: 44 ft: 64 corp: 25/512b lim: 4096 exec/s: 2392252 rss: 42Mb L: 79/84 MS: 2 ChangeASCIIInt-EraseBytes-
#9598848	REDUCE cov: 44 ft: 64 corp: 25/511b lim: 4096 exec/s: 1919769 rss: 42Mb L: 83/83 MS: 3 ChangeASCIIInt-CopyPart-EraseBytes-
#9814779	REDUCE cov: 44 ft: 64 corp: 25/510b lim: 4096 exec/s: 1962955 rss: 42Mb L: 78/83 MS: 1 EraseBytes-
#10224210	REDUCE cov: 44 ft: 64 corp: 25/509b lim: 4096 exec/s: 2044842 rss: 42Mb L: 77/83 MS: 1 EraseBytes-
#10954398	REDUCE cov: 44 ft: 64 corp: 25/508b lim: 4096 exec/s: 2190879 rss: 42Mb L: 45/83 MS: 3 EraseBytes-CopyPart-EraseBytes-
#11984210	REDUCE cov: 44 ft: 64 corp: 25/507b lim: 4096 exec/s: 1997368 rss: 42Mb L: 82/82 MS: 2 EraseBytes-CopyPart-
#12161867	REDUCE cov: 44 ft: 64 corp: 25/506b lim: 4096 exec/s: 2026977 rss: 42Mb L: 81/81 MS: 2 CrossOver-EraseBytes-
#12182913	REDUCE cov: 44 ft: 64 corp: 25/504b lim: 4096 exec/s: 2030485 rss: 42Mb L: 79/79 MS: 1 EraseBytes-
#13266440	REDUCE cov: 44 ft: 64 corp: 25/503b lim: 4096 exec/s: 2211073 rss: 42Mb L: 78/78 MS: 2 EraseBytes-CopyPart-
#13869279	REDUCE cov: 44 ft: 64 corp: 25/502b lim: 4096 exec/s: 1981325 rss: 42Mb L: 77/77 MS: 4 ChangeBinInt-EraseBytes-ChangeASCIIInt-CrossOver-
#14507176	REDUCE cov: 44 ft: 64 corp: 25/501b lim: 4096 exec/s: 2072453 rss: 42Mb L: 76/77 MS: 2 CopyPart-EraseBytes-
#16777216	pulse  cov: 44 ft: 64 corp: 25/501b lim: 4096 exec/s: 2097152 rss: 42Mb
#16806548	REDUCE cov: 44 ft: 64 corp: 25/500b lim: 4096 exec/s: 2100818 rss: 42Mb L: 75/77 MS: 2 EraseBytes-CrossOver-
#33554432	pulse  cov: 44 ft: 64 corp: 25/500b lim: 4096 exec/s: 1973790 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 25/500b lim: 4096 exec/s: 1917396 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 25/500b lim: 4096 exec/s: 1917396 rss: 42Mb
#231470988	DONE   cov: 44 ft: 64 corp: 25/500b lim: 4096 exec/s: 1912983 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000" # Uses: 5379449
"\001\000\000\000" # Uses: 5380483
"\001\000" # Uses: 5446376
"\001\000\000\000\000\000\000\225" # Uses: 4991406
###### End of recommended dictionary. ######
Done 231470988 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.T1lnQ0A0x7 corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.HyvFI0xhWK corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#33466677	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 309876 rss: 42Mb L: 244/2905 MS: 2 InsertByte-EraseBytes-
#33548826	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 310637 rss: 42Mb L: 30/2905 MS: 4 ChangeByte-EraseBytes-ChangeBinInt-PersAutoDict- DE: "\001t"-
#33554432	pulse  cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 310689 rss: 42Mb
#33931315	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 308466 rss: 42Mb L: 66/2905 MS: 4 EraseBytes-CopyPart-ShuffleBytes-EraseBytes-
#34114083	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 310128 rss: 42Mb L: 13/2905 MS: 3 EraseBytes-EraseBytes-CopyPart-
#34252351	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 308579 rss: 42Mb L: 12/2905 MS: 3 CopyPart-ChangeByte-EraseBytes-
#34515620	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 308175 rss: 42Mb L: 114/2905 MS: 4 ChangeBinInt-EraseBytes-ChangeByte-ChangeBit-
#34522588	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 308237 rss: 42Mb L: 47/2905 MS: 3 PersAutoDict-EraseBytes-CopyPart- DE: "\000\000\034\000\001"-
#34647164	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 309349 rss: 42Mb L: 97/2905 MS: 1 EraseBytes-
#35398356	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 307811 rss: 42Mb L: 65/2905 MS: 2 ShuffleBytes-EraseBytes-
#35684737	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 307627 rss: 42Mb L: 92/2905 MS: 1 EraseBytes-
#36452403	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 306322 rss: 42Mb L: 2891/2905 MS: 1 EraseBytes-
#36456240	REDUCE cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 306354 rss: 42Mb L: 243/2905 MS: 2 EraseBytes-InsertByte-
#36960775	DONE   cov: 247 ft: 694 corp: 131/24Kb lim: 4096 exec/s: 305460 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 61632
"\003www\006goozle\003com\000\000\001\000\001" # Uses: 60917
"\004\000" # Uses: 61388
"\371\377\377\377" # Uses: 61031
"\001\000\000\000" # Uses: 61510
"\011\000\000\000\000\000\000\000" # Uses: 60905
"!\000\000\000\000\000\000\000" # Uses: 61161
"\001\000\000\000\000\000\000H" # Uses: 61584
"\001\367" # Uses: 60775
"\003www\006google\003com\000\000\001\000\001" # Uses: 60810
"\001\000\001w\006goo-le\003com\000\000\001\000\001" # Uses: 60424
"7\000\000\000\000\000\000\000" # Uses: 61289
"L\000\000\000\000\000\000\000" # Uses: 61237
"\001\000\000\000\000\000\000T" # Uses: 61494
"\255\000" # Uses: 61165
"\001\000\000\000\000\000\000\225" # Uses: 60689
"\000\000\034\000\001" # Uses: 60821
"\261\000\000\000\000\000\000\000" # Uses: 60832
"\000\022" # Uses: 61085
"#\000\000\000\000\000\000\000" # Uses: 60966
"\000\000\000\371" # Uses: 60989
"&\000" # Uses: 60872
"\003e\003cmm\000\000\001\000\001\300\014\000w\001wl\300\020" # Uses: 60312
"\261\000" # Uses: 60638
"\001\000\000w" # Uses: 60792
"7\000\000\000" # Uses: 60508
"\003pww\006google\003com\000\000\001\000\001" # Uses: 59714
"\021\000\000\000\000\000\000\000" # Uses: 60411
"7\000" # Uses: 60223
"\012\000\000\000\000\000\000\000" # Uses: 60033
"\377\377\377\376" # Uses: 59684
"\001\000\000\000\000\000\000\010" # Uses: 59810
"\377\377\377\377\377\377\377\377" # Uses: 59622
"\003www\006goo`le\003com\000\000\001\000\001" # Uses: 59295
"\032\000\000\000" # Uses: 60102
"\003www\006google\003Eom\000\000\001\000\001" # Uses: 58080
"\000\000\000\000\000\000\000\376" # Uses: 58773
"/\000" # Uses: 58892
"\276\377\377\377" # Uses: 58499
"5\000\000\000" # Uses: 58204
"\003www\006gooz" # Uses: 58029
"\001t" # Uses: 57677
"w\000" # Uses: 56665
"\271\000\000\000\000\000\000\000" # Uses: 55375
"\376\377\377\377\377\377\377\377" # Uses: 53495
"\017\000\000\000\000\000\000\000" # Uses: 53267
"\377\377\377\377\377\377\377\011" # Uses: 52021
"\004nai\022\004test\000\000\034\000\001" # Uses: 51699
"\001\010" # Uses: 51259
"\003www\006goyzle\003com\000\000\001\000\001" # Uses: 50354
"\001\000\000\000\000\000\000o" # Uses: 50289
"\003www\006goog:e\003com\000\000\001\000\001" # Uses: 48867
"\003www\006go\001tle\003bom\000\000\001\000\001" # Uses: 47167
"\000\000\000\000\000\000\000\002" # Uses: 46527
"UUUUUUU\005" # Uses: 41293
"\001\000\000\000\000\000\000\013" # Uses: 41160
"\003www\006google\003pww\006google\003com\000\000\001\000\001" # Uses: 33195
"\001v" # Uses: 28681
"\003www\006go\177z" # Uses: 28142
"C\000\000\000\000\000\000\000" # Uses: 19604
"1\000\000\000" # Uses: 17729
"\002\000" # Uses: 12017
"\004name\004test\000\000\034\000\001" # Uses: 7850
###### End of recommended dictionary. ######
Done 36960775 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.HyvFI0xhWK corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.IuYrPGPPdl corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#8346723	REDUCE cov: 101 ft: 260 corp: 56/1122b lim: 4096 exec/s: 1391120 rss: 42Mb L: 8/132 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#8388608	pulse  cov: 101 ft: 260 corp: 56/1122b lim: 4096 exec/s: 1398101 rss: 42Mb
#8574946	REDUCE cov: 101 ft: 260 corp: 56/1117b lim: 4096 exec/s: 1429157 rss: 42Mb L: 81/132 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#9170112	REDUCE cov: 101 ft: 260 corp: 56/1113b lim: 4096 exec/s: 1528352 rss: 42Mb L: 77/132 MS: 1 EraseBytes-
#9274225	REDUCE cov: 101 ft: 264 corp: 57/1129b lim: 4096 exec/s: 1545704 rss: 42Mb L: 16/132 MS: 3 ChangeBinInt-ChangeByte-CopyPart-
#9354206	REDUCE cov: 101 ft: 264 corp: 57/1128b lim: 4096 exec/s: 1559034 rss: 42Mb L: 76/132 MS: 1 EraseBytes-
#10353169	REDUCE cov: 101 ft: 264 corp: 57/1118b lim: 4096 exec/s: 1479024 rss: 42Mb L: 11/132 MS: 3 EraseBytes-ChangeASCIIInt-ChangeBit-
#10380485	REDUCE cov: 101 ft: 264 corp: 57/1114b lim: 4096 exec/s: 1482926 rss: 42Mb L: 72/132 MS: 1 EraseBytes-
#12296647	REDUCE cov: 101 ft: 265 corp: 58/1223b lim: 4096 exec/s: 1366294 rss: 42Mb L: 109/132 MS: 2 ChangeBit-CopyPart-
#12540993	REDUCE cov: 101 ft: 265 corp: 58/1222b lim: 4096 exec/s: 1393443 rss: 42Mb L: 71/132 MS: 1 EraseBytes-
#12702915	REDUCE cov: 101 ft: 265 corp: 58/1219b lim: 4096 exec/s: 1411435 rss: 42Mb L: 106/132 MS: 2 ChangeBinInt-EraseBytes-
#12922852	REDUCE cov: 101 ft: 267 corp: 59/1290b lim: 4096 exec/s: 1435872 rss: 42Mb L: 71/132 MS: 2 ChangeBit-CrossOver-
#13053438	REDUCE cov: 101 ft: 267 corp: 59/1287b lim: 4096 exec/s: 1450382 rss: 42Mb L: 103/132 MS: 1 EraseBytes-
#14272084	REDUCE cov: 101 ft: 281 corp: 60/1358b lim: 4096 exec/s: 1427208 rss: 42Mb L: 71/132 MS: 1 CopyPart-
#14639715	NEW    cov: 101 ft: 283 corp: 61/1429b lim: 4096 exec/s: 1463971 rss: 42Mb L: 71/132 MS: 1 ChangeBinInt-
#14907116	REDUCE cov: 101 ft: 283 corp: 61/1428b lim: 4096 exec/s: 1355192 rss: 42Mb L: 71/132 MS: 1 EraseBytes-
#14931562	NEW    cov: 101 ft: 285 corp: 62/1499b lim: 4096 exec/s: 1357414 rss: 42Mb L: 71/132 MS: 1 CopyPart-
#16777216	pulse  cov: 101 ft: 285 corp: 62/1499b lim: 4096 exec/s: 1398101 rss: 42Mb
#17981996	REDUCE cov: 101 ft: 285 corp: 62/1492b lim: 4096 exec/s: 1383230 rss: 42Mb L: 14/132 MS: 4 ChangeBinInt-ChangeByte-ChangeBinInt-EraseBytes-
#19338848	NEW    cov: 101 ft: 286 corp: 63/1563b lim: 4096 exec/s: 1381346 rss: 42Mb L: 71/132 MS: 2 ChangeBit-CopyPart-
#20077508	REDUCE cov: 101 ft: 286 corp: 63/1561b lim: 4096 exec/s: 1434107 rss: 42Mb L: 13/132 MS: 5 EraseBytes-ChangeBit-CMP-EraseBytes-InsertByte- DE: "\001\000\000\000\000\000\000\000"-
#20111264	REDUCE cov: 101 ft: 286 corp: 63/1557b lim: 4096 exec/s: 1436518 rss: 42Mb L: 9/132 MS: 1 EraseBytes-
#20119585	REDUCE cov: 101 ft: 286 corp: 63/1556b lim: 4096 exec/s: 1437113 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#22204508	REDUCE cov: 101 ft: 286 corp: 63/1555b lim: 4096 exec/s: 1387781 rss: 42Mb L: 72/132 MS: 1 EraseBytes-
#23078059	REDUCE cov: 101 ft: 286 corp: 63/1554b lim: 4096 exec/s: 1442378 rss: 42Mb L: 71/132 MS: 1 EraseBytes-
#24234972	REDUCE cov: 101 ft: 286 corp: 63/1553b lim: 4096 exec/s: 1425586 rss: 42Mb L: 29/132 MS: 1 EraseBytes-
#24584479	REDUCE cov: 101 ft: 286 corp: 63/1545b lim: 4096 exec/s: 1365804 rss: 42Mb L: 12/132 MS: 2 EraseBytes-ChangeBinInt-
#27220058	REDUCE cov: 101 ft: 286 corp: 63/1543b lim: 4096 exec/s: 1432634 rss: 42Mb L: 21/132 MS: 4 EraseBytes-ChangeBinInt-CMP-CrossOver- DE: "\004\000\000 "-
#27244026	REDUCE cov: 101 ft: 286 corp: 63/1541b lim: 4096 exec/s: 1433896 rss: 42Mb L: 19/132 MS: 3 ChangeBit-CMP-EraseBytes- DE: "\000\000\000\000\000\000\000\023"-
#27313149	REDUCE cov: 101 ft: 286 corp: 63/1536b lim: 4096 exec/s: 1365657 rss: 42Mb L: 14/132 MS: 2 PersAutoDict-EraseBytes- DE: "\001\006"-
#27313368	REDUCE cov: 101 ft: 286 corp: 63/1529b lim: 4096 exec/s: 1365668 rss: 42Mb L: 7/132 MS: 4 ChangeBinInt-ChangeBinInt-EraseBytes-ChangeBit-
#27460239	REDUCE cov: 101 ft: 286 corp: 63/1528b lim: 4096 exec/s: 1373011 rss: 42Mb L: 6/132 MS: 1 EraseBytes-
#27578103	REDUCE cov: 101 ft: 286 corp: 63/1520b lim: 4096 exec/s: 1378905 rss: 42Mb L: 6/132 MS: 4 ChangeBinInt-ChangeBit-EraseBytes-EraseBytes-
#27578220	REDUCE cov: 101 ft: 286 corp: 63/1519b lim: 4096 exec/s: 1378911 rss: 42Mb L: 5/132 MS: 2 ShuffleBytes-EraseBytes-
#33554432	pulse  cov: 101 ft: 286 corp: 63/1519b lim: 4096 exec/s: 1398101 rss: 42Mb
#35488300	NEW    cov: 101 ft: 289 corp: 64/1648b lim: 4096 exec/s: 1419532 rss: 42Mb L: 129/132 MS: 5 CopyPart-ChangeByte-ChangeByte-CrossOver-CopyPart-
#35875699	NEW    cov: 101 ft: 291 corp: 65/1777b lim: 4096 exec/s: 1379834 rss: 42Mb L: 129/132 MS: 1 CopyPart-
#35894455	NEW    cov: 101 ft: 293 corp: 66/2029b lim: 4096 exec/s: 1380555 rss: 42Mb L: 252/252 MS: 1 CopyPart-
#35907106	REDUCE cov: 101 ft: 293 corp: 66/1923b lim: 4096 exec/s: 1381042 rss: 42Mb L: 146/146 MS: 1 EraseBytes-
#36003439	REDUCE cov: 101 ft: 293 corp: 66/1913b lim: 4096 exec/s: 1384747 rss: 42Mb L: 136/136 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#36119085	REDUCE cov: 101 ft: 293 corp: 66/1909b lim: 4096 exec/s: 1389195 rss: 42Mb L: 125/136 MS: 1 EraseBytes-
#36510206	REDUCE cov: 101 ft: 293 corp: 66/1900b lim: 4096 exec/s: 1404238 rss: 42Mb L: 127/132 MS: 1 EraseBytes-
#36976505	REDUCE cov: 101 ft: 293 corp: 66/1899b lim: 4096 exec/s: 1422173 rss: 42Mb L: 4/132 MS: 4 ShuffleBytes-EraseBytes-ChangeBit-ChangeBit-
#37525362	REDUCE cov: 101 ft: 293 corp: 66/1895b lim: 4096 exec/s: 1389828 rss: 42Mb L: 125/132 MS: 2 ShuffleBytes-EraseBytes-
#38851819	REDUCE cov: 101 ft: 308 corp: 67/2019b lim: 4096 exec/s: 1387564 rss: 42Mb L: 124/132 MS: 2 EraseBytes-CopyPart-
#39597448	REDUCE cov: 101 ft: 308 corp: 67/2014b lim: 4096 exec/s: 1414194 rss: 42Mb L: 7/132 MS: 4 InsertByte-EraseBytes-ShuffleBytes-EraseBytes-
#41071282	REDUCE cov: 101 ft: 308 corp: 67/2010b lim: 4096 exec/s: 1416251 rss: 42Mb L: 25/132 MS: 4 EraseBytes-ChangeBit-InsertByte-CrossOver-
#41393599	REDUCE cov: 101 ft: 308 corp: 67/2007b lim: 4096 exec/s: 1379786 rss: 42Mb L: 22/132 MS: 2 CMP-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#42058985	REDUCE cov: 101 ft: 308 corp: 67/2006b lim: 4096 exec/s: 1401966 rss: 42Mb L: 21/132 MS: 1 EraseBytes-
#42792906	REDUCE cov: 101 ft: 308 corp: 67/2003b lim: 4096 exec/s: 1380416 rss: 42Mb L: 124/132 MS: 1 EraseBytes-
#43320177	REDUCE cov: 101 ft: 310 corp: 68/2127b lim: 4096 exec/s: 1397425 rss: 42Mb L: 124/132 MS: 1 ChangeBinInt-
#43441855	REDUCE cov: 101 ft: 310 corp: 68/2124b lim: 4096 exec/s: 1401350 rss: 42Mb L: 18/132 MS: 3 ChangeASCIIInt-EraseBytes-ChangeBinInt-
#45380522	REDUCE cov: 101 ft: 310 corp: 68/2121b lim: 4096 exec/s: 1418141 rss: 42Mb L: 4/132 MS: 2 EraseBytes-ChangeBinInt-
#48147425	REDUCE cov: 101 ft: 310 corp: 68/2120b lim: 4096 exec/s: 1416100 rss: 42Mb L: 52/132 MS: 3 ChangeASCIIInt-ChangeBit-EraseBytes-
#48638786	REDUCE cov: 101 ft: 310 corp: 68/2119b lim: 4096 exec/s: 1389679 rss: 42Mb L: 124/132 MS: 1 EraseBytes-
#51393939	REDUCE cov: 101 ft: 310 corp: 68/2117b lim: 4096 exec/s: 1427609 rss: 42Mb L: 35/132 MS: 3 ChangeBit-EraseBytes-CrossOver-
#52521019	REDUCE cov: 101 ft: 310 corp: 68/2116b lim: 4096 exec/s: 1419487 rss: 42Mb L: 124/132 MS: 5 ChangeBinInt-ChangeByte-EraseBytes-ChangeByte-CopyPart-
#58488787	REDUCE cov: 101 ft: 310 corp: 68/2112b lim: 4096 exec/s: 1426555 rss: 42Mb L: 48/132 MS: 3 CopyPart-ChangeByte-EraseBytes-
#62391004	REDUCE cov: 101 ft: 314 corp: 69/2147b lim: 4096 exec/s: 1417977 rss: 42Mb L: 35/132 MS: 2 CrossOver-CopyPart-
#67108864	pulse  cov: 101 ft: 314 corp: 69/2147b lim: 4096 exec/s: 1427848 rss: 42Mb
#79969838	REDUCE cov: 101 ft: 314 corp: 69/2139b lim: 4096 exec/s: 1428032 rss: 42Mb L: 40/132 MS: 4 EraseBytes-ChangeASCIIInt-EraseBytes-ChangeBit-
#109808012	REDUCE cov: 101 ft: 314 corp: 69/2138b lim: 4096 exec/s: 1444842 rss: 42Mb L: 4/132 MS: 4 CopyPart-ChangeBinInt-EraseBytes-CrossOver-
#122776485	REDUCE cov: 101 ft: 314 corp: 69/2137b lim: 4096 exec/s: 1444429 rss: 42Mb L: 13/132 MS: 3 ChangeBinInt-EraseBytes-ChangeBinInt-
#134217728	pulse  cov: 101 ft: 314 corp: 69/2137b lim: 4096 exec/s: 1443201 rss: 42Mb
#153256189	REDUCE cov: 101 ft: 314 corp: 69/2136b lim: 4096 exec/s: 1445813 rss: 42Mb L: 20/132 MS: 4 InsertByte-ChangeASCIIInt-EraseBytes-ChangeBit-
#174970829	DONE   cov: 101 ft: 314 corp: 69/2136b lim: 4096 exec/s: 1446039 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\000" # Uses: 1428898
"\377\377" # Uses: 1503926
"\377\377\377\377\377\377\377\010" # Uses: 1427486
"\002\000" # Uses: 1504003
"\371?\000\340" # Uses: 1495659
"\001\006" # Uses: 1505824
"\000\000\000\000" # Uses: 1491841
"\377\377\377\377\377\377\377\377" # Uses: 1427465
"\201\000\000\016" # Uses: 1449771
"\004\000\000 " # Uses: 1216975
"\000\000\000\000\000\000\000\023" # Uses: 1154954
###### End of recommended dictionary. ######
Done 174970829 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.IuYrPGPPdl corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.njkrtlU5Ms corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\253\252\252\252\252\252\252\012" # Uses: 898
"u\000\000\000\000\000\000\000" # Uses: 905
"\200\001\000\000\000\000\000\000" # Uses: 900
"\007\000\000\000\000\000\000\000" # Uses: 853
"3\000\000\000\000\000\000\000" # Uses: 792
"K\377\377\377" # Uses: 794
"\020\377\377\377\377\377\377\377" # Uses: 830
"\001\000\000\035" # Uses: 774
"\222\266\004\377" # Uses: 797
"\021\000\000\000\000\000\000\000" # Uses: 798
":\000\000\000" # Uses: 851
"V\000" # Uses: 788
"\377\377\377I" # Uses: 797
"\\\000" # Uses: 813
"\377\377\377\377\377\377\377\017" # Uses: 815
"\000\000\370\377" # Uses: 784
"L\000\000\000" # Uses: 780
"\001\021" # Uses: 778
"\004\000" # Uses: 688
"\377\377\377\377\377\377\377\362" # Uses: 647
"\001\000\000\000\000\000\000\004" # Uses: 700
"\377\377\377\377\377\377\012\224" # Uses: 697
"\001\000\000[" # Uses: 636
"\001\013" # Uses: 638
"\006\000\000\000\000\000\000\000" # Uses: 609
"Y\000\000\000" # Uses: 587
"t\000\000\000" # Uses: 618
"\000@\013\377" # Uses: 604
"\221\001\000\000\000\000\000\000" # Uses: 582
"\377\000" # Uses: 645
"\360\013" # Uses: 673
"\002\000\000\000\000\000\000\200" # Uses: 575
"R\000\000\000\000\000\000\000" # Uses: 599
"\005\000" # Uses: 568
"\377\007\000\000\000\000\000\000" # Uses: 544
"\032\000\000\000\000\000\000\000" # Uses: 523
"\225\000\000\000\000\000\000\000" # Uses: 498
"\001\000\000\037" # Uses: 510
"\036\001\000\000\000\000\000\000" # Uses: 491
"\330\011\000\000\000\000\000\000" # Uses: 466
"\377\377\377\024" # Uses: 499
"\001\000\000\000\000\000\005t" # Uses: 459
"\377Z" # Uses: 450
":\000\000\000\000\000\000\000" # Uses: 488
"\000\000\000\000\000\000\005\362" # Uses: 469
"\026\001\000\000\000\000\000\000" # Uses: 457
"OK\022\377" # Uses: 403
"\000r" # Uses: 468
"\377\377\3779" # Uses: 472
"\024\001\000\000\000\000\000\000" # Uses: 443
"\377\377\306\222" # Uses: 453
"\000^" # Uses: 389
"\201\000\000\000\000\000\000\003" # Uses: 372
"\257\000\000\000\000\000\000\000" # Uses: 377
"\001\000\000\000\000\000\000\001" # Uses: 366
"\377\377\260\000" # Uses: 370
"\000O" # Uses: 360
"\377L" # Uses: 325
"\376\377\377\377\377\377\377\017" # Uses: 301
"Q\006\000\000\000\000\000\000" # Uses: 330
"\001\000\000\000\000\000\000\017" # Uses: 269
"\377\377\377W" # Uses: 274
"\003\000" # Uses: 302
"\377\012" # Uses: 259
"\377W\377\371" # Uses: 272
"\000\033" # Uses: 234
"\004\222I$\222I$\222" # Uses: 224
"\377\377\377\377\377\377\000r" # Uses: 179
"\014\000\000\000" # Uses: 189
"\001\000\000\000\000\000\005\200" # Uses: 175
"\000\000\000\000\000\000\011\242" # Uses: 164
"K\000" # Uses: 129
"\001\000\000\000\000\000\000\002" # Uses: 113
"\000\005" # Uses: 102
"\001\000\000\000\000\000\003\327" # Uses: 84
"\000\\" # Uses: 71
"\001\000\000\000\000\000\000:" # Uses: 42
"[\000" # Uses: 30
###### End of recommended dictionary. ######
Done 1866543 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.njkrtlU5Ms corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.EwkeGWWLCp corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\003\000" # Uses: 370
"\005\005\005\000\000" # Uses: 427
"\015\005\005\005\005" # Uses: 409
"\001\000\000\000\000\000\000\224" # Uses: 378
":\000\000\000\000\000\000\000" # Uses: 377
"\200\000\000\000\000\000\000\000" # Uses: 350
"\005\005\005\005\212" # Uses: 391
"\016\000\000\000\000\000\000\000" # Uses: 325
"\005\005\016E\005" # Uses: 329
"ttps " # Uses: 362
"\000," # Uses: 375
"\005\005\005zi" # Uses: 339
"\005\005\005.\005" # Uses: 363
"\005\005\005\016\005" # Uses: 363
"\001\003" # Uses: 316
"\005\017\005\377\377" # Uses: 354
"\001\000\000\000\000\000\000\010" # Uses: 329
"\377~" # Uses: 320
"\005\005\005\005\001" # Uses: 336
"\377B" # Uses: 290
"\000\000\377 " # Uses: 307
"\377\377\377\377\377\377\377?" # Uses: 303
"\377\377\377\377\377\377\377\007" # Uses: 298
"\005\005\005(\005" # Uses: 288
"\005\000\000\000" # Uses: 276
"\001\000\000\000\000\000\000\013" # Uses: 260
"\000\000\000\000\000\000\000\007" # Uses: 275
"\377\377\377T" # Uses: 256
"\377\377\377\377\377\377\377\006" # Uses: 245
"\377\377\377\377\377\377\377\036" # Uses: 227
"\377\000\000\000\000\000\000\000" # Uses: 232
"\000\000\000\0011\005\000\000\000\000\000\005\000\000\005\005\005\005\005\005\005\005" # Uses: 225
"\005\005/5." # Uses: 235
"\377\377\377\377\377\377\377\002" # Uses: 270
"\000\000\000\000\000\000\000\006" # Uses: 238
"\005\005\005\005\377" # Uses: 251
";;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;;" # Uses: 192
"\005\374\005\272\005" # Uses: 222
"\377\377\377\377\377\377\377\023" # Uses: 204
"Q\005" # Uses: 236
"\000\000\000\243" # Uses: 219
"\027\001\000\000\000\000\000\000" # Uses: 195
"\005\005\017\005\005" # Uses: 208
"\377\377\377\377\377\377\377\016" # Uses: 213
"\000\000\000\000\000\003>8" # Uses: 183
"\000\000\000\000\000\000\000\375" # Uses: 158
"\377\377\377\377\377\377\001\302" # Uses: 189
"\005\005\005\005\330" # Uses: 192
"<\000\000\000\000\000\000\000" # Uses: 161
"\001\252\252\252\252\252\252\252" # Uses: 198
"\001\000\000\000\000\000\000\007" # Uses: 185
"\001\000\000\000\000\000\000\031" # Uses: 177
"\005\005\005\306\005" # Uses: 195
"\377`" # Uses: 145
"\000\000\000\000\000\000\206\000\000\000\000\000\000\000\000\000\0000\251\000\000\000" # Uses: 168
"\004UUUUUUU" # Uses: 146
"\001\000\000\000\000\000\000\015" # Uses: 134
"\001\000\000\000\000\000\000@" # Uses: 148
"\000\000\000\000\000\000\000\000\000\000\000\000\000\004\000\000\000\0000\251\000\000" # Uses: 145
"\005\212\005\005\005" # Uses: 126
"\000?" # Uses: 125
"L\000\000\000" # Uses: 134
"\377\377\377\377\377\377\377\013" # Uses: 114
"\377\377X\377\377" # Uses: 80
"\377\367\377\377" # Uses: 91
"\005\005\377\377\377" # Uses: 82
"\377\377\377\377\377\377\377\177" # Uses: 105
"\001\001\000\000" # Uses: 76
"\003\350\272.\213\242\350\272" # Uses: 61
"\000\177" # Uses: 47
"\000\000\000G" # Uses: 27
"\377\377\377\377\377\377\377\027" # Uses: 38
"\001\000\000\000\000\000\000-" # Uses: 33
"\021\021\021\021\021\021\021\0212\021\021\021\021\021\021\021\021" # Uses: 23
"\0005" # Uses: 13
"\001\350\272.\213\242\350\272" # Uses: 17
"@\000\000\000\000\000\000\000" # Uses: 12
"\001\000\000\000\000\000\000\006" # Uses: 0
###### End of recommended dictionary. ######
Done 1613175 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.EwkeGWWLCp corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.CoYzrmFPLK corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000u" # Uses: 740
"\377\007\005s" # Uses: 746
"\220\000\000\000\000\000\000\000" # Uses: 710
"\001\001" # Uses: 714
"\001\000\000\000\000\000\000\303" # Uses: 749
"\000L\377\262" # Uses: 687
"\377\377\377\377\377\377\000\032" # Uses: 740
"w\000\000\000\000\000\000\000" # Uses: 692
"\213\377\376\000" # Uses: 702
"\024\305\001\000\000\000\000\000" # Uses: 716
"q\001" # Uses: 685
"\377\377\377\377\377\377\377'" # Uses: 651
"\000\000\000\000\000\000\000_" # Uses: 659
"%\235\373\000" # Uses: 669
"\267\002\001\000" # Uses: 693
"\376\006\004\000" # Uses: 668
"X\000\000\000\000\000\000\000" # Uses: 647
"\001\001\005s" # Uses: 674
"\004\000\000\000\000\000\000\000" # Uses: 604
"p\000\000\000\000\000\000\000" # Uses: 651
"\024\007\000\000\000\000\000\000" # Uses: 635
"\354\000" # Uses: 636
"\027\314" # Uses: 675
"\001\004\006\376" # Uses: 649
"\012\252\252\252\252\252\252\252" # Uses: 619
"\377\010\377\372" # Uses: 589
"5\000\000\000" # Uses: 551
"\001\000\000\000\000\000\000u" # Uses: 595
"\377\377\377\377\377\377\377\000" # Uses: 620
"\203\000\000\000\000\000\000\000" # Uses: 550
"f\012\000\000\000\000\000\000" # Uses: 570
"\000\000\000\011" # Uses: 533
"c\377\374\000" # Uses: 538
"\016\002" # Uses: 561
"\026\000\000\000" # Uses: 544
"\376\371" # Uses: 511
"\321\000\000\000" # Uses: 457
"\001\000\000\000\000\000\000\025" # Uses: 440
"e\015\000\000\000\000\000\000" # Uses: 439
"\243\375\375\000" # Uses: 446
"\000+" # Uses: 437
"\011\000" # Uses: 429
"\377\377\377\377\377\377\377\004" # Uses: 371
"\005\000\000\000\000\000\000\000" # Uses: 383
"\000\000\000\000\000\000\001\364" # Uses: 376
"{\004" # Uses: 340
"\377\376\376\234" # Uses: 364
"\001\000\000\000\000\000\000\010" # Uses: 379
"\000\000\000\000\000\000\010&" # Uses: 369
"\002\000\000\000\000\000\000\000" # Uses: 321
"\\\000\000\000\000\000\000\000" # Uses: 334
"\377\377\377\003" # Uses: 317
"$\000" # Uses: 295
"\000\000\000\000\000\000\003\270" # Uses: 285
"\004\000" # Uses: 203
"\207\016\017\000" # Uses: 221
"R\000" # Uses: 239
"\371\3649\000" # Uses: 203
" \000\000\000\000\000\000\000" # Uses: 186
"\001=\000J" # Uses: 189
"\000\377\000\026" # Uses: 188
"\000\006\371\350" # Uses: 163
"\02028\000" # Uses: 145
"u\377,\000" # Uses: 126
"@\000\000\000\000\000\000\000" # Uses: 99
"\361\377\006\000" # Uses: 111
"Z\001\000\000\000\000\000\000" # Uses: 106
"\000\000\000\000\000\000\000\367" # Uses: 99
"\377\377\002\313" # Uses: 65
"\031\376\005\000" # Uses: 65
"@\001\000\000\000\000\000\000" # Uses: 34
"\001\011" # Uses: 36
"\001\000\000\000\000\000\000}" # Uses: 40
"\377\000\000H" # Uses: 36
"\001\000\000\000\000\000\000\352" # Uses: 33
"O\000\000\000\000\000\000\000" # Uses: 9
"\377~\376\211" # Uses: 6
"\001\000\000\000\000\000\000i" # Uses: 6
###### End of recommended dictionary. ######
Done 1861395 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.CoYzrmFPLK corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.eoYD5skfOP corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000\000\000\000\000d" # Uses: 572
"\000\000\000\000\000\000\000\015" # Uses: 546
"J\000" # Uses: 572
"\000\000\000\000\000\000\000K" # Uses: 577
"L\000" # Uses: 569
"h\000" # Uses: 513
"\377\377\377\377\377\377\3770" # Uses: 562
"'\001\000\000\000\000\000\000" # Uses: 486
"\201\001\000\000\000\000\000\000" # Uses: 537
"a\000\000\000\000\000\000\000" # Uses: 527
"\247\000\000\000\000\000\000\000" # Uses: 542
"\001\000\000~" # Uses: 506
"UnknownFramePayload 8" # Uses: 476
"\363\000" # Uses: 485
"\000\000\000h" # Uses: 462
"\001\024" # Uses: 462
"\000\000\000\000\000\000\000\332" # Uses: 474
"\243\000\000\000" # Uses: 458
"\377\377\0051" # Uses: 468
"\376\377\377\377\377\377\377\377" # Uses: 459
"\022\001" # Uses: 460
"G\000\000\000\000\000\000\000" # Uses: 467
"g\032" # Uses: 443
"\000\002" # Uses: 437
"\377\377\377J" # Uses: 405
"J\000\000\000" # Uses: 404
"\015\000\000\000" # Uses: 372
"g\000\000\000\000\000\000\000" # Uses: 363
"\001\000\000\366" # Uses: 363
"\035\000" # Uses: 369
"\023\000\000\000\000\000\000\000" # Uses: 343
"\006\325" # Uses: 362
"\376\377\377\377" # Uses: 363
"\037X" # Uses: 335
"Z\023\000\000" # Uses: 323
"\230\004\000\000\000\000\000\000" # Uses: 322
"\000\000\000f" # Uses: 300
"\214\000" # Uses: 271
"\001\000\032\255" # Uses: 294
"\264\000\000\000\000\000\000\000" # Uses: 306
"\000\000\030\004" # Uses: 300
"\001\000\000\000\000\000\000\020" # Uses: 283
"\371\001\000\000" # Uses: 300
"M\000\000\000\000\000\000\000" # Uses: 286
"C\000\000\000\000\000\000\000" # Uses: 269
"\000\000\000\000\000\000\0008" # Uses: 251
"\001\000\032~" # Uses: 241
"\320\002\000\000\000\000\000\000" # Uses: 257
"\021\000\000\000\000\000\000\000" # Uses: 231
"\022\000\000\000" # Uses: 245
"\273\001\000\000\000\000\000\000" # Uses: 226
"\000\000\000\000\000\000\000\237" # Uses: 252
"\033\337" # Uses: 244
"\000\000\000\000\000\000\000\006" # Uses: 241
"\001\011" # Uses: 208
"\000\001" # Uses: 180
"\000\345" # Uses: 201
"\245\007\000\000\000\000\000\000" # Uses: 203
"\377\377\377\001" # Uses: 193
"\001\000\000\"" # Uses: 205
"\224\016" # Uses: 198
"\276\000\000\000" # Uses: 192
"\001\003" # Uses: 186
"\026\000\000\000\000\000\000\000" # Uses: 200
"\251\000\000\000\000\000\000\000" # Uses: 174
"\000\000\000\027" # Uses: 176
"\027\000\000\000" # Uses: 138
"\306\000" # Uses: 151
"\001\000\000\000\000\000\000=" # Uses: 125
"\001\000\000\000\000\000\033p" # Uses: 124
"\210\000\000\000\000\000\000\000" # Uses: 111
"\001\000\000\005" # Uses: 89
"L\000\000\000\000\000\000\000" # Uses: 105
"\000\000\000\000\000\000\000\235" # Uses: 50
"\026\000\000\000" # Uses: 49
"\371\000\000\000\000\000\000\000" # Uses: 30
"\000\026" # Uses: 39
"\001\000\000\011" # Uses: 3
###### End of recommended dictionary. ######
Done 3806440 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.eoYD5skfOP corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.D6eG40u0rP corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#19754987	REDUCE cov: 134 ft: 571 corp: 152/15835b lim: 4096 exec/s: 207947 rss: 42Mb L: 16/1785 MS: 2 EraseBytes-CopyPart-
#19812692	REDUCE cov: 134 ft: 571 corp: 152/15809b lim: 4096 exec/s: 208554 rss: 42Mb L: 1284/1785 MS: 5 CopyPart-ChangeByte-ChangeBit-EraseBytes-CopyPart-
#19869087	REDUCE cov: 134 ft: 571 corp: 152/15791b lim: 4096 exec/s: 206969 rss: 42Mb L: 724/1785 MS: 5 ChangeBit-ChangeBinInt-EraseBytes-PersAutoDict-CopyPart- DE: "\376\377\377\377\377\377\377\377"-
#20144853	REDUCE cov: 134 ft: 571 corp: 152/15760b lim: 4096 exec/s: 207678 rss: 42Mb L: 1754/1754 MS: 1 EraseBytes-
#20237432	REDUCE cov: 134 ft: 572 corp: 153/15806b lim: 4096 exec/s: 208633 rss: 42Mb L: 46/1754 MS: 4 EraseBytes-ChangeASCIIInt-CopyPart-CopyPart-
#20264753	REDUCE cov: 134 ft: 572 corp: 153/15804b lim: 4096 exec/s: 206783 rss: 42Mb L: 87/1754 MS: 1 EraseBytes-
#20577694	REDUCE cov: 134 ft: 572 corp: 153/15796b lim: 4096 exec/s: 207855 rss: 42Mb L: 234/1754 MS: 1 EraseBytes-
#21036970	REDUCE cov: 134 ft: 572 corp: 153/15795b lim: 4096 exec/s: 208286 rss: 42Mb L: 167/1754 MS: 1 EraseBytes-
#21112132	REDUCE cov: 134 ft: 572 corp: 153/15793b lim: 4096 exec/s: 206981 rss: 42Mb L: 488/1754 MS: 2 ChangeBinInt-EraseBytes-
#21557021	REDUCE cov: 134 ft: 572 corp: 153/15791b lim: 4096 exec/s: 207279 rss: 42Mb L: 86/1754 MS: 4 ChangeBinInt-ChangeASCIIInt-InsertByte-EraseBytes-
#21842013	REDUCE cov: 134 ft: 572 corp: 153/15788b lim: 4096 exec/s: 208019 rss: 42Mb L: 164/1754 MS: 2 EraseBytes-CopyPart-
#21858980	REDUCE cov: 134 ft: 572 corp: 153/15785b lim: 4096 exec/s: 208180 rss: 42Mb L: 200/1754 MS: 2 ChangeBit-EraseBytes-
#21886767	REDUCE cov: 134 ft: 572 corp: 153/15784b lim: 4096 exec/s: 208445 rss: 42Mb L: 163/1754 MS: 2 InsertByte-EraseBytes-
#21947973	REDUCE cov: 134 ft: 572 corp: 153/15782b lim: 4096 exec/s: 209028 rss: 42Mb L: 79/1754 MS: 1 EraseBytes-
#22037981	REDUCE cov: 134 ft: 572 corp: 153/15762b lim: 4096 exec/s: 207905 rss: 42Mb L: 1264/1754 MS: 3 ChangeBit-CMP-EraseBytes- DE: "\024\000\000\000"-
#22291795	REDUCE cov: 134 ft: 572 corp: 153/15738b lim: 4096 exec/s: 208334 rss: 42Mb L: 1045/1754 MS: 4 ChangeBinInt-EraseBytes-PersAutoDict-CrossOver- DE: "\001\014"-
#22382206	REDUCE cov: 134 ft: 572 corp: 153/15736b lim: 4096 exec/s: 207242 rss: 42Mb L: 198/1754 MS: 1 EraseBytes-
#22451819	REDUCE cov: 134 ft: 572 corp: 153/15726b lim: 4096 exec/s: 207887 rss: 42Mb L: 1744/1744 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#22636819	REDUCE cov: 134 ft: 572 corp: 153/15716b lim: 4096 exec/s: 207677 rss: 42Mb L: 224/1744 MS: 5 ShuffleBytes-ShuffleBytes-ShuffleBytes-ChangeBit-EraseBytes-
#22769766	REDUCE cov: 134 ft: 572 corp: 153/15714b lim: 4096 exec/s: 208896 rss: 42Mb L: 94/1744 MS: 2 ChangeASCIIInt-EraseBytes-
#22814627	REDUCE cov: 134 ft: 572 corp: 153/15712b lim: 4096 exec/s: 207405 rss: 42Mb L: 529/1744 MS: 1 EraseBytes-
#22983650	REDUCE cov: 134 ft: 572 corp: 153/15710b lim: 4096 exec/s: 208942 rss: 42Mb L: 106/1744 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#23034264	REDUCE cov: 134 ft: 572 corp: 153/15709b lim: 4096 exec/s: 207515 rss: 42Mb L: 6/1744 MS: 4 ChangeByte-ChangeByte-CopyPart-EraseBytes-
#23611155	REDUCE cov: 134 ft: 572 corp: 153/15705b lim: 4096 exec/s: 208948 rss: 42Mb L: 220/1744 MS: 1 EraseBytes-
#23675691	REDUCE cov: 134 ft: 572 corp: 153/15703b lim: 4096 exec/s: 207681 rss: 42Mb L: 80/1744 MS: 1 EraseBytes-
#24036243	REDUCE cov: 134 ft: 572 corp: 153/15699b lim: 4096 exec/s: 209010 rss: 42Mb L: 90/1744 MS: 2 EraseBytes-CopyPart-
#24289753	REDUCE cov: 134 ft: 572 corp: 153/15659b lim: 4096 exec/s: 209394 rss: 42Mb L: 1704/1704 MS: 5 ShuffleBytes-ShuffleBytes-PersAutoDict-EraseBytes-InsertRepeatedBytes- DE: "\376\377\377\377\377\377\377\377"-
#24400759	REDUCE cov: 134 ft: 572 corp: 153/15658b lim: 4096 exec/s: 208553 rss: 42Mb L: 197/1704 MS: 1 EraseBytes-
#24633956	REDUCE cov: 134 ft: 572 corp: 153/15656b lim: 4096 exec/s: 208762 rss: 42Mb L: 486/1704 MS: 2 ChangeBit-EraseBytes-
#25147846	DONE   cov: 134 ft: 572 corp: 153/15656b lim: 4096 exec/s: 207833 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\013" # Uses: 50224
"\000\000" # Uses: 52612
"\377\377" # Uses: 52371
"\000\000\000\000\000\000\000\000" # Uses: 50081
"\377\377\377\377\377\377\377\377" # Uses: 50275
"\001\000\000\001" # Uses: 51772
"\377\377\377\377" # Uses: 51361
"\377\377\377\004" # Uses: 51300
"\025\000\000\000\000\000\000\000" # Uses: 50257
"\001\000\000\000" # Uses: 51762
"\377\377\377\377\377\377\377\013" # Uses: 50012
"\023\000\000\000\000\000\000\000" # Uses: 50208
"\011\000\000\000\000\000\000\000" # Uses: 49753
"\377\377\377\377\377\377\377\026" # Uses: 50365
"(\000\000\000" # Uses: 51427
"8\000\000\000" # Uses: 51286
"\001\000\000\021" # Uses: 51729
"\277\376\377\377" # Uses: 51460
"\000\000\000\014" # Uses: 51237
"\001\000\000\000\000\000\000\000" # Uses: 50102
"&\000\000\000\000\000\000\000" # Uses: 49423
"\000\000\000\000\000\000\254\245" # Uses: 50038
"\001\000\000\000\000\000\000\026" # Uses: 49918
"\000\000\000\000" # Uses: 51536
"\036\000" # Uses: 51606
"\001\000" # Uses: 51426
"\376\377\377\377\377\377\377\377" # Uses: 49419
"\225\000" # Uses: 50899
"\004\000\000\000\000\000\000\000" # Uses: 48950
"\376\377\377\377\377\377\377\007" # Uses: 49000
"\000\000\000\000\000\000\000!" # Uses: 48713
"\001." # Uses: 50697
"\000\000\000\005" # Uses: 50457
"\026\000" # Uses: 50214
"\000\000\000\000\000\000\000\023" # Uses: 48363
"\001\014" # Uses: 50302
"\377\377\377\015" # Uses: 45695
"\001\032" # Uses: 45851
"\006\000\000\000\000\000\000\000" # Uses: 42961
"\377\377\377\377\377\377\377\001" # Uses: 42720
"\377\377\377\377\377\001\306\264" # Uses: 42482
"O\000" # Uses: 43812
"\033\000" # Uses: 42909
"\377\003" # Uses: 40386
"\023\000" # Uses: 26477
"\377;" # Uses: 16745
"\024\000\000\000" # Uses: 5847
###### End of recommended dictionary. ######
Done 25147846 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.D6eG40u0rP corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.2VcD2gsD68 corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"contngth" # Uses: 420
"set-sfer-encodang" # Uses: 378
"\000\000\000\034" # Uses: 382
"tra.nsfer-" # Uses: 390
"%n" # Uses: 363
"tra.nsfeh-e" # Uses: 360
"proproxy-authenthent" # Uses: 366
"\000\000\000\000\000\000\000\010" # Uses: 357
"proxy-authenti" # Uses: 385
"\377\377\377\003" # Uses: 411
"\377\006" # Uses: 363
"TO`K" # Uses: 388
"oh" # Uses: 343
"cs" # Uses: 359
"set" # Uses: 366
"\377\377\377\377\377\377\377\022" # Uses: 338
"\377\377\377\377\377\377\377t" # Uses: 315
"\000\000\000\202" # Uses: 303
"~on" # Uses: 318
".n" # Uses: 337
"data" # Uses: 301
"~o" # Uses: 310
"&oset-cookieok" # Uses: 293
"\025\000\000\000" # Uses: 321
"Q\300\205\246" # Uses: 282
"con0icat" # Uses: 317
"transng" # Uses: 249
"set-cok2" # Uses: 273
"wn" # Uses: 242
"\001\000\000\000\000\000\000\004" # Uses: 229
"\021\000\000\000" # Uses: 240
"\377\016" # Uses: 225
"\377\020" # Uses: 235
"connsfeook" # Uses: 247
"\006UUUUUUU" # Uses: 220
"zn" # Uses: 203
"ln" # Uses: 207
"dunength" # Uses: 212
"conticat" # Uses: 234
"g\345m," # Uses: 203
"\227\001" # Uses: 175
"\020\000\000\000" # Uses: 156
"0e" # Uses: 158
"prozyte" # Uses: 170
"\244\000\000\000\000\000\000\000" # Uses: 160
"0eehe" # Uses: 165
"dn" # Uses: 170
"of" # Uses: 138
"proz" # Uses: 161
"ko" # Uses: 156
"dat" # Uses: 149
"\377\377\377V" # Uses: 135
"=\353\006S\344\263n\000" # Uses: 102
"\000\000\000\002" # Uses: 124
"?\377\377\376" # Uses: 127
"\001\000\000\001" # Uses: 128
"nor" # Uses: 113
"\177\377\377\377\377\377\377\370" # Uses: 110
"\377\377\377\020" # Uses: 86
"tocokie" # Uses: 109
"\000\000\000\000\000\000\0020" # Uses: 77
"\001\002" # Uses: 78
"\377\002" # Uses: 77
"pon" # Uses: 73
"se" # Uses: 70
"en" # Uses: 60
"\001\000\000\000\000\000\000\017" # Uses: 61
"con0icateb" # Uses: 60
"lacotino" # Uses: 41
"on2" # Uses: 32
"\000\000\0013" # Uses: 53
"enticae" # Uses: 36
"\001\003" # Uses: 35
"pru" # Uses: 17
"j\241\345\302" # Uses: 7
"ra-opyu" # Uses: 8
"\377\377\377\377\377\377\377v" # Uses: 16
"oon" # Uses: 8
###### End of recommended dictionary. ######
Done 1648503 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.2VcD2gsD68 corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.EiaNyB4h2U corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"h.v 2tved" # Uses: 1365
"\377\377\006\321" # Uses: 1405
"Y\002\000\000" # Uses: 1430
"\377\377\377\002" # Uses: 1390
"\377\377\377\016" # Uses: 1402
"\003\377\377\377\377\377\377\377" # Uses: 1332
"evti 5     h" # Uses: 1355
"\010Lo  x" # Uses: 1307
"-n" # Uses: 1273
"\014\014\014\0141.101 vacdion:" # Uses: 1281
"\377\377\377\377\377\377\000a" # Uses: 1227
"\377\377\377\377\377\377\003\310" # Uses: 1210
"\024\332\343\252" # Uses: 1246
"\001\000\000\000\000\000\000\013" # Uses: 1217
"h\263JJJ\377\377\377\377\377\377\001\372(---JJAJJJJJ\226\217o/\235bar1234\26563457K: 5" # Uses: 1079
"\037N" # Uses: 1126
"p\261\262r" # Uses: 1175
"\014\014\034o2.101 z" # Uses: 1102
"?1" # Uses: 1083
"2\001" # Uses: 1081
"\014-1Az 200=:oicti\235atgiciod" # Uses: 1030
"\021$\001\000\000\000\000\000" # Uses: 974
"\377\377\377\377\377\377\377\017" # Uses: 972
"\013 foAn:co\232ti\377\377\377\377\377\377\377\377ok%e:gth:" # Uses: 887
"\377\377\377\377\377\377\377\004" # Uses: 988
"\014-1Az 200=:oi: \235\235atgichod" # Uses: 893
"\014-1Az 200=:oi: \235\235atgiciod" # Uses: 942
"\006UUUUUUU" # Uses: 913
"\000\000\000\000\000\000\000\012" # Uses: 901
"\377\377\377\377\377\377\0043" # Uses: 913
"\325\316" # Uses: 915
"\377\377\377\377\377\377\0017" # Uses: 808
"\377\377\377\377\377\377\377\377\377\377" # Uses: 764
"\251\343\332\025" # Uses: 785
"04HTTP\3661.0    4 f" # Uses: 741
"-Le0" # Uses: 740
"\010Loced" # Uses: 744
"~1" # Uses: 775
"\377\377\377\005" # Uses: 774
")1" # Uses: 738
"-2th:-1" # Uses: 698
"\377\001" # Uses: 722
"\377\377\377\010" # Uses: 679
"\377\377\377\377\377\377\377\337" # Uses: 610
"cw\0141.101 va`dio:n:oa21O" # Uses: 542
"\000\000" # Uses: 601
"\267#\000\000" # Uses: 536
"TT" # Uses: 571
": 1" # Uses: 528
"(2" # Uses: 522
"\001\000\000\014" # Uses: 518
"\377\377\377\377\377\377\3776" # Uses: 481
"A\235\235\235\235\235\235\235\235\235\235\235\235o\222\213\232\316Leng 2" # Uses: 467
"cao*ved" # Uses: 415
"\377\377\002\220" # Uses: 433
"\377\377\377\377\377\377\377N" # Uses: 437
"leb" # Uses: 407
"\001\252\252\252\252\252\252\252" # Uses: 404
"h\374" # Uses: 408
"\000\000\021\333" # Uses: 340
"-\377" # Uses: 333
"h\263\263\263\263\263\263\263\263\263\263\366\374\263\263\263\263\263\263\263\263\263\263\263\263\263\263\263tt\377HT.2 301 Moved\272" # Uses: 267
"ev h" # Uses: 311
"% Q\327" # Uses: 252
"1\030" # Uses: 247
"\377\377\377\001" # Uses: 178
"\010Loc Mo" # Uses: 180
"11Tt\374" # Uses: 178
"\014\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011w:baden\011\264" # Uses: 151
"\014\014\014   %::\336y/" # Uses: 151
"\000\000\000\000\000\000\000\242" # Uses: 127
"\014\014\014  )Th" # Uses: 130
"\001\000\000\000\000\000\000\000" # Uses: 73
"ent-\377" # Uses: 79
"d] /: x" # Uses: 87
"\377\377\002\204" # Uses: 64
"\014\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\011\014\014: 2\014" # Uses: 46
"\377\377\377\024" # Uses: 19
###### End of recommended dictionary. ######
Done 3608932 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.EiaNyB4h2U corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.RAV25QjZHX corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"u\037^\313" # Uses: 1526
"\007\000\000\000\000\000\000\000" # Uses: 1525
"\376\377\377\377\377\377\377\177" # Uses: 1561
"\266\035\355\323" # Uses: 1506
"\377\377\377\005" # Uses: 1424
"\234\377\377\377" # Uses: 1557
"\377\377\377\377\377\377\377\177" # Uses: 1394
"\377\377\377\377\377\377\377n" # Uses: 1397
"<\012\217n" # Uses: 1386
"\377\017\000\000\000\000\000\000" # Uses: 1357
":@" # Uses: 1351
"\353\2557\033" # Uses: 1440
"\000\005" # Uses: 1323
"\004\000\000\000" # Uses: 1400
"\013\252\252\252\252\252\252\252" # Uses: 1353
"\006UUUUUUU" # Uses: 1329
"\034\000\000\000\000\000\000\000" # Uses: 1362
"\377\377\377\011" # Uses: 1319
"\377\377\377\377\377\377\000\224" # Uses: 1305
"40 OK" # Uses: 1254
"\377?\000\000\000\000\000\000" # Uses: 1313
"\333\333\333\333 1" # Uses: 1302
"\001\000\000\000\000\000\000\016" # Uses: 1282
"W\333\301\263" # Uses: 1238
"\000\000\000\000\000\000\000\004" # Uses: 1226
"\377\377\377\377\377\377\377\003" # Uses: 1218
"\035\334\036\253" # Uses: 1192
"\012\000\000\000\000\000\000\000" # Uses: 1209
"+\340\002\000\000\000\000\000" # Uses: 1189
"L4\3364" # Uses: 1205
"\0341" # Uses: 1194
"\022\000\000\000\000\000\000\000" # Uses: 1164
"\022\000\000\000" # Uses: 1209
"nt-L0e0 OK" # Uses: 1153
"\000\000\000\000\000\000@\000" # Uses: 1148
"eK" # Uses: 1146
"\001\007" # Uses: 1121
"\377\377\377\003" # Uses: 1074
"/\256\277\316" # Uses: 991
"\010\366\334o" # Uses: 991
"\012\000\000\000" # Uses: 1028
"s_\257\242" # Uses: 1013
"\000\000\000\003" # Uses: 912
"VUUUUUU\005" # Uses: 860
"\001\000\000\000\000\000\000\001" # Uses: 805
"\3401" # Uses: 807
"\264\211\004\312" # Uses: 786
"\001\000\000\000\000\000\000\005" # Uses: 796
"\217S\372+" # Uses: 809
"*\257L\253" # Uses: 761
"|1" # Uses: 711
".Ag," # Uses: 712
"P\001\000\000\000\000\000\000" # Uses: 693
"\000\000\000\001" # Uses: 686
"4\003" # Uses: 652
"04" # Uses: 577
"\001\000\000\000\000\000\000\010" # Uses: 597
"\264\215N(" # Uses: 525
"+\000\000\000" # Uses: 510
"4#" # Uses: 519
"-04 T00 :@" # Uses: 527
"\003\000" # Uses: 461
"\377\377\377\377\377\377\013\215" # Uses: 456
"\377\377\377\004" # Uses: 415
"\002\000\000\000\000\000\000\000" # Uses: 404
"-4" # Uses: 366
"041otn C<" # Uses: 345
"\000\000\000\000\000\000\000\007" # Uses: 331
"d\000" # Uses: 330
"\215\376\377\377" # Uses: 286
"\001\005" # Uses: 292
"\377\377\377\377\377\377\377M" # Uses: 262
"\377\377" # Uses: 194
"\35741~" # Uses: 141
"\377\000" # Uses: 153
"`4" # Uses: 94
"\377\377\377\377\377\377\002\203" # Uses: 67
"V\333\301\263" # Uses: 29
###### End of recommended dictionary. ######
Done 2458461 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.RAV25QjZHX corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.uVGR9PRWg2 corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\003" # Uses: 63688
"\004\000" # Uses: 64000
"\006\000\000\000\000\000\000\000" # Uses: 63577
"\377\377\377\377\377\377\377$" # Uses: 63319
"\377\377\377\377\377\377q\037" # Uses: 63237
"\377\377\377\377\377\377\377\377" # Uses: 63649
"\000\000\000\000\000\000\000;" # Uses: 63817
"\377\377\377\377\377\377\377\003" # Uses: 62600
"l\000\000\000\000\000\000\000" # Uses: 63223
"\000\017" # Uses: 63581
"\001\000\000\000\000\003_\253" # Uses: 62688
"\003\000\000\000\000\000\000\000" # Uses: 63075
"\377\377\377\377\377\377\377\001" # Uses: 62443
"\335\377\377\377" # Uses: 63728
"chromium.or\012" # Uses: 60806
"chromium.org" # Uses: 60109
"Y\000\000\000\000\000\000\000" # Uses: 62744
"\017\000\000\000\000\000\000\000" # Uses: 62695
"\376\377\377\377\377\377\377\377" # Uses: 63082
"\000\000\000\000\000\000\000\234" # Uses: 62649
"\001\000\000\000\000\000\000\020" # Uses: 63015
"\002\000\000\000\000\000\000\000" # Uses: 62553
"\235\377\377\377" # Uses: 62605
"chromi2m.or\012" # Uses: 60296
"chromi)m.or\012" # Uses: 59509
"7\000\000\000" # Uses: 62606
"\377\377\377\224" # Uses: 62545
"\203\332\000\000\000\000\000\000" # Uses: 61566
"\005\000\000\000" # Uses: 62480
"\007\000\000\000\000\000\000\000" # Uses: 61516
"chropium.org" # Uses: 59404
"\013\000\000\000" # Uses: 62037
"chromium.op\012" # Uses: 59106
"\376\377\377\231" # Uses: 61472
"-\000\000\000\000\000\000\000" # Uses: 61018
"\332\377\377\377" # Uses: 61595
"\367\377\377\377" # Uses: 61776
"o\000\000\000" # Uses: 61981
"\000\000\000\217" # Uses: 62054
"\343\377\377\377" # Uses: 61557
"h\000\000\000\000\000\000\000" # Uses: 61057
";\000\000\000\000\000\000\000" # Uses: 61086
"\001\014" # Uses: 61884
"-\000" # Uses: 61616
"\000\000\000\244" # Uses: 60916
"\006\000" # Uses: 61373
"6\000\000\000\000\000\000\000" # Uses: 60272
"chromium.wrg" # Uses: 58030
"\376\377\377\314" # Uses: 60618
"c\246romium.org" # Uses: 58054
"chromium.o\026\012" # Uses: 57839
"O\000\000\000\000\000\000\000" # Uses: 59295
"\377\377\377\377\377\377\377Q" # Uses: 59963
"\370\377\377\377" # Uses: 60569
"\000\000\000\024" # Uses: 59859
"ch?omium.org" # Uses: 56727
"chrm\001\000\000\000.o\002g" # Uses: 56269
"\000\000\000\374" # Uses: 59411
"chrm\010chr.o\002g" # Uses: 56170
"\377\377\377\377\377\377\377K" # Uses: 58423
"chromium.wr." # Uses: 55663
"chrovium.org" # Uses: 55115
"\020\000\000\000" # Uses: 57939
"\000\000\000\000\000\000\0000" # Uses: 57604
"chromium.or`" # Uses: 54442
"h\000\000\000" # Uses: 56558
"ceromium.org" # Uses: 53395
"\371\377\377\377" # Uses: 55555
"\000\000\000m" # Uses: 55315
"thomiium.org" # Uses: 52853
"1\000" # Uses: 54378
" \000\000\000\000\000\000\000" # Uses: 53545
"\375\377\377\377" # Uses: 52348
"chromiu?.org" # Uses: 48954
"\363\377\377\377" # Uses: 41400
"\000\0001\000\000g\000\000" # Uses: 24679
"chromium.~rg" # Uses: 22628
"\373\377\377\377" # Uses: 22849
###### End of recommended dictionary. ######
Done 61555406 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.uVGR9PRWg2 corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.d9te0Ku8x1 corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"rsion" # Uses: 1922
"\244C\001\000\000\000\000\000" # Uses: 1752
"tType" # Uses: 1883
"neeSuq" # Uses: 1822
"Sequersi" # Uses: 1772
"7\000\000\000" # Uses: 1835
"\001\000\000\017" # Uses: 1846
"\001\006" # Uses: 1845
"cke" # Uses: 1867
"bomSequen.8765432NotAypel" # Uses: 1494
"\000\000\000\024" # Uses: 1836
"g\377\377\377" # Uses: 1761
"\001\000\000\000\000\000\002\000" # Uses: 1718
"\330\377\377\377" # Uses: 1779
"VersiNer" # Uses: 1738
"\377\011\356\006" # Uses: 1697
"Sequeer" # Uses: 1626
"\000\000\000\003" # Uses: 1725
"\000\000\000\002" # Uses: 1693
"\351\377\377\377" # Uses: 1769
"Ver628" # Uses: 1699
"\001\004" # Uses: 1790
";\000\000\000" # Uses: 1664
"Ver6288" # Uses: 1550
"\004\000" # Uses: 1809
"smeLl" # Uses: 1609
"Se" # Uses: 1702
"VersiNotAfContent" # Uses: 1463
"Sequ" # Uses: 1618
"rs" # Uses: 1651
"No" # Uses: 1605
"\000\000\000\000\000\002\264\004" # Uses: 1426
"Contpe" # Uses: 1549
"\001\000\000\003" # Uses: 1588
"Versipe" # Uses: 1520
"de" # Uses: 1509
"Versio9" # Uses: 1464
"numl," # Uses: 1443
"\001\000\000\000\000\000\004\232" # Uses: 1373
"\000\000\000\000\000\000\000+" # Uses: 1438
"NUtAfte" # Uses: 1399
"\000\000\000\372" # Uses: 1452
"\377\013" # Uses: 1484
"\013\000" # Uses: 1485
"Vn" # Uses: 1435
"5\001\000\000\000\000\000\000" # Uses: 1340
"SequesmeLl" # Uses: 1306
"\365\377\377\377" # Uses: 1361
"\001\000\000," # Uses: 1369
"NotAyuen" # Uses: 1325
"Fersquen" # Uses: 1210
"NottAfConte" # Uses: 1156
"Sequesm" # Uses: 1192
"'\000\000\000\000\000\000\000" # Uses: 1176
"Ver}iNo" # Uses: 1170
"Sepe" # Uses: 1251
"bUUUUUUUUUUUUUUUUUUUUUUUUUUUUUU0ll" # Uses: 968
"Fer" # Uses: 1161
"LotAfttTyp" # Uses: 914
"VersiQo" # Uses: 946
"\003\000\000\000\000\000\000\000" # Uses: 897
"Vers" # Uses: 877
"VersiNot" # Uses: 685
"ne" # Uses: 721
"\001\000\000\000\000\000\000&" # Uses: 631
"\000\000\000\371" # Uses: 705
"NotAfttType" # Uses: 549
",\006\000\000" # Uses: 591
"3kolSkol765" # Uses: 423
"VersimSequenn" # Uses: 377
"VersiAftNoContentTy" # Uses: 367
"mbe" # Uses: 353
"LotAfttType" # Uses: 335
"%\000" # Uses: 198
"mo}So" # Uses: 186
"Versyuen" # Uses: 159
"Ver763341" # Uses: 116
"\377\377\377\377\377\377\377&" # Uses: 27
###### End of recommended dictionary. ######
Done 5293243 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.d9te0Ku8x1 corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.hqYKSJ0v1I corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 122
```
#1869171	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 64454 rss: 42Mb L: 416/1634 MS: 2 CrossOver-EraseBytes-
#1875296	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 64665 rss: 42Mb L: 103/1634 MS: 5 ChangeBit-ChangeBinInt-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#1933598	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 64453 rss: 42Mb L: 489/1634 MS: 2 CopyPart-EraseBytes-
#1934583	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 64486 rss: 42Mb L: 480/1634 MS: 5 ChangeByte-CrossOver-ChangeASCIIInt-CMP-EraseBytes- DE: "\002\000\000\000\000\000\000\000"-
#2035367	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63605 rss: 42Mb L: 99/1634 MS: 2 EraseBytes-CopyPart-
#2095925	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63512 rss: 42Mb L: 96/1634 MS: 3 CopyPart-ShuffleBytes-EraseBytes-
#2097152	pulse  cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63550 rss: 42Mb
#2236679	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63905 rss: 42Mb L: 230/1634 MS: 4 CopyPart-ChangeBit-ChangeBinInt-EraseBytes-
#2260720	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 64592 rss: 42Mb L: 160/1634 MS: 1 EraseBytes-
#2301017	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63917 rss: 42Mb L: 104/1634 MS: 2 CMP-EraseBytes- DE: "\020\000\000\000\000\000\000\000"-
#2414470	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63538 rss: 42Mb L: 103/1634 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#2580142	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 62930 rss: 42Mb L: 225/1634 MS: 2 EraseBytes-PersAutoDict- DE: "\004\000\000\000"-
#2629195	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 64126 rss: 42Mb L: 224/1634 MS: 3 ChangeByte-EraseBytes-InsertByte-
#2674517	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63678 rss: 42Mb L: 98/1634 MS: 2 CrossOver-EraseBytes-
#2763335	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 64263 rss: 42Mb L: 225/1634 MS: 3 ChangeByte-EraseBytes-CrossOver-
#2783624	REDUCE cov: 187 ft: 596 corp: 103/24Kb lim: 4096 exec/s: 63264 rss: 42Mb L: 98/1634 MS: 4 ShuffleBytes-CMP-EraseBytes-InsertRepeatedBytes- DE: "\377\377\377\377\377\377\377\003"-
#2964595	NEW    cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63076 rss: 42Mb L: 1600/1634 MS: 1 CMP- DE: "\377\377"-
#3464583	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64158 rss: 42Mb L: 97/1634 MS: 3 ChangeASCIIInt-CrossOver-EraseBytes-
#3493001	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63509 rss: 42Mb L: 96/1634 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#3689228	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63607 rss: 42Mb L: 896/1634 MS: 2 EraseBytes-InsertByte-
#3704865	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63876 rss: 42Mb L: 96/1634 MS: 2 CopyPart-EraseBytes-
#3714607	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64044 rss: 42Mb L: 146/1634 MS: 2 EraseBytes-InsertRepeatedBytes-
#3721554	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64164 rss: 42Mb L: 143/1634 MS: 2 ChangeASCIIInt-EraseBytes-
#3723887	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64204 rss: 42Mb L: 140/1634 MS: 3 InsertByte-InsertRepeatedBytes-EraseBytes-
#3728474	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64284 rss: 42Mb L: 139/1634 MS: 2 ChangeBit-EraseBytes-
#3732906	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64360 rss: 42Mb L: 135/1634 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000\000\000\000\000\000\012"-
#3739602	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64475 rss: 42Mb L: 132/1634 MS: 1 EraseBytes-
#3740503	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63398 rss: 42Mb L: 130/1634 MS: 1 EraseBytes-
#3772090	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63933 rss: 42Mb L: 129/1634 MS: 2 InsertByte-EraseBytes-
#4194304	pulse  cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63550 rss: 42Mb
#5126520	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64081 rss: 42Mb L: 459/1634 MS: 5 ShuffleBytes-InsertByte-ChangeByte-EraseBytes-CMP- DE: "\002\000\000\000\000\000\000\000"-
#5216672	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64403 rss: 42Mb L: 458/1634 MS: 2 ChangeBinInt-EraseBytes-
#5275787	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64338 rss: 42Mb L: 455/1634 MS: 5 ChangeBinInt-CrossOver-InsertByte-CopyPart-EraseBytes-
#5798340	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64426 rss: 42Mb L: 449/1634 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#5886833	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63987 rss: 42Mb L: 857/1634 MS: 3 EraseBytes-InsertByte-PersAutoDict- DE: "Henu"-
#6232727	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64254 rss: 42Mb L: 856/1634 MS: 4 InsertRepeatedBytes-CopyPart-EraseBytes-EraseBytes-
#6266883	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 63947 rss: 42Mb L: 834/1634 MS: 1 EraseBytes-
#6678095	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64212 rss: 42Mb L: 185/1634 MS: 2 EraseBytes-CrossOver-
#6680706	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64237 rss: 42Mb L: 178/1634 MS: 1 EraseBytes-
#6680754	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64238 rss: 42Mb L: 166/1634 MS: 3 InsertByte-EraseBytes-InsertRepeatedBytes-
#6695540	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64380 rss: 42Mb L: 165/1634 MS: 1 EraseBytes-
#6710079	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64519 rss: 42Mb L: 164/1634 MS: 4 InsertRepeatedBytes-EraseBytes-ChangeBit-CrossOver-
#6740012	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64190 rss: 42Mb L: 162/1634 MS: 3 CopyPart-ShuffleBytes-EraseBytes-
#6856484	REDUCE cov: 187 ft: 597 corp: 104/26Kb lim: 4096 exec/s: 64079 rss: 42Mb L: 161/1634 MS: 2 EraseBytes-InsertByte-
#7151938	REDUCE cov: 187 ft: 597 corp: 104/25Kb lim: 4096 exec/s: 64431 rss: 42Mb L: 384/1634 MS: 4 PersAutoDict-ShuffleBytes-ShuffleBytes-EraseBytes- DE: "\001\000\000\000\000\000\000\006"-
#7757658	DONE   cov: 187 ft: 597 corp: 104/25Kb lim: 4096 exec/s: 64112 rss: 42Mb
###### Recommended dictionary. ######
"\010\000\000\000\000\000\000\000" # Uses: 23327
"\377\377\377\377\377\377\377\377" # Uses: 23110
"\004\000\000\000\000\000\000\000" # Uses: 23562
"\001\000" # Uses: 23597
"\000\000\000\000" # Uses: 23050
"\001\000\000\000" # Uses: 23436
"\001\000\000\000\000\000\000\012" # Uses: 23181
"\001\000\000\000\000\000\0024" # Uses: 23469
"Genu" # Uses: 23327
"\001\000\000\000\000\000\000\000" # Uses: 23299
"\001\000\000\000\000\000\000\006" # Uses: 23538
"\377\377\377\377" # Uses: 23284
"\030\000\000\000\000\000\000\000" # Uses: 23487
"\005UUUUUUV" # Uses: 23132
"\010\377\377\377\377\377\377\377" # Uses: 23443
"\003\000\000\000\000\000\000\000" # Uses: 23291
"\377\377\377\377\377\377\377\007" # Uses: 23115
"\001\000\000\000\000\000\000\023" # Uses: 23006
"\001\000\000\000\000\000\000\303" # Uses: 23395
"\377\377" # Uses: 23314
"\002\000\000\000\000\000\000\000" # Uses: 23075
"\377\377\377\377\377\377\377\000" # Uses: 23024
"\377\377\377\377\377\377\377\003" # Uses: 23048
"Henu" # Uses: 22901
"\001\000\000\000\000\000\000\004" # Uses: 22924
"\001\000\000\000\000\000\000\001" # Uses: 22899
"\000\000\000\000\000\000\000\205" # Uses: 22141
"\004\000\000\000" # Uses: 17752
"\006\377\377\377\377\377\377\377" # Uses: 17141
"\021\000\000\000" # Uses: 17170
"\020\000\000\000\000\000\000\000" # Uses: 15690
###### End of recommended dictionary. ######
Done 7757658 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.hqYKSJ0v1I corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.AWBj2TvQJN corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#6643678	REDUCE cov: 435 ft: 692 corp: 126/16089b lim: 4096 exec/s: 58277 rss: 42Mb L: 64/3637 MS: 2 EraseBytes-CopyPart-
#6646741	REDUCE cov: 435 ft: 692 corp: 126/16060b lim: 4096 exec/s: 58304 rss: 42Mb L: 504/3637 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#6647488	REDUCE cov: 435 ft: 692 corp: 126/16055b lim: 4096 exec/s: 58311 rss: 42Mb L: 167/3637 MS: 2 ChangeBit-EraseBytes-
#6649659	REDUCE cov: 435 ft: 692 corp: 126/16049b lim: 4096 exec/s: 58330 rss: 42Mb L: 161/3637 MS: 1 EraseBytes-
#6663175	REDUCE cov: 435 ft: 692 corp: 126/16018b lim: 4096 exec/s: 57940 rss: 42Mb L: 681/3637 MS: 1 CrossOver-
#6664061	REDUCE cov: 435 ft: 692 corp: 126/16016b lim: 4096 exec/s: 57948 rss: 42Mb L: 95/3637 MS: 1 EraseBytes-
#6679049	REDUCE cov: 435 ft: 692 corp: 126/16008b lim: 4096 exec/s: 58078 rss: 42Mb L: 447/3637 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#6680780	REDUCE cov: 435 ft: 692 corp: 126/15993b lim: 4096 exec/s: 58093 rss: 42Mb L: 264/3637 MS: 1 EraseBytes-
#6681966	REDUCE cov: 435 ft: 692 corp: 126/15991b lim: 4096 exec/s: 58104 rss: 42Mb L: 159/3637 MS: 1 EraseBytes-
#6709977	REDUCE cov: 435 ft: 692 corp: 126/15984b lim: 4096 exec/s: 58347 rss: 42Mb L: 440/3637 MS: 1 EraseBytes-
#6754823	REDUCE cov: 435 ft: 692 corp: 126/15983b lim: 4096 exec/s: 58231 rss: 42Mb L: 107/3637 MS: 1 EraseBytes-
#6781399	REDUCE cov: 435 ft: 692 corp: 126/15980b lim: 4096 exec/s: 57960 rss: 42Mb L: 3090/3637 MS: 1 EraseBytes-
#6784165	REDUCE cov: 435 ft: 692 corp: 126/15974b lim: 4096 exec/s: 57984 rss: 42Mb L: 258/3637 MS: 1 EraseBytes-
#6825900	REDUCE cov: 435 ft: 693 corp: 127/18Kb lim: 4096 exec/s: 58341 rss: 42Mb L: 3210/3637 MS: 5 ShuffleBytes-ChangeBit-CrossOver-CopyPart-CopyPart-
#6839934	NEW    cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 57965 rss: 42Mb L: 4009/4009 MS: 4 ChangeBit-EraseBytes-CopyPart-CopyPart-
#6860922	REDUCE cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 58143 rss: 42Mb L: 864/4009 MS: 3 CMP-ChangeBit-CrossOver- DE: "\377\377\377\377"-
#6862795	REDUCE cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 58159 rss: 42Mb L: 494/4009 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#6874350	REDUCE cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 58257 rss: 42Mb L: 3203/4009 MS: 5 InsertByte-ChangeBit-ChangeASCIIInt-ChangeByte-EraseBytes-
#6897341	REDUCE cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 57960 rss: 42Mb L: 617/4009 MS: 1 EraseBytes-
#6942103	REDUCE cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 58337 rss: 42Mb L: 438/4009 MS: 2 InsertByte-EraseBytes-
#6949759	REDUCE cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 57914 rss: 42Mb L: 254/4009 MS: 1 EraseBytes-
#6965612	REDUCE cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 58046 rss: 42Mb L: 593/4009 MS: 3 CopyPart-ShuffleBytes-EraseBytes-
#6999662	DONE   cov: 435 ft: 694 corp: 128/22Kb lim: 4096 exec/s: 57848 rss: 42Mb
###### Recommended dictionary. ######
"\027\000\000\000\000\000\000\000" # Uses: 14750
"\377\377\377\377\377\377\377\017" # Uses: 15021
",\000\000\000\000\000\000\000" # Uses: 15063
"\376\377\377\377\377\377\377\377" # Uses: 14856
"\377\377\377\377\377\377\377\003" # Uses: 14953
"\377\377\377\377\377\377\377$" # Uses: 15088
"\332K/\001\014\03530.2.268435343.32212254" # Uses: 12187
"\001\000\000\000\000\000\000{" # Uses: 14555
"K/\001\014H0.0.0.0.327808.129.0.0.0.0.0.44.0.7936.16128.7936.720575940" # Uses: 10609
"\001\000\000\002" # Uses: 15532
"100.\006\012+\006\001\004\001\202\332K/\001\014 16089.1.70.128" # Uses: 11814
"\004\000\000\000\000\000\000\000" # Uses: 14766
"\001\000\000\000\000\000\000`" # Uses: 14577
"\377\377" # Uses: 15809
"q\001" # Uses: 15865
"\377\377\377\377\377\377\001\332" # Uses: 14574
"\377\377\377\377" # Uses: 15284
"\375\377\377\377" # Uses: 15444
"\000\006" # Uses: 15404
"\020\000\000 " # Uses: 14908
"\000\000\000\000\000\000\001\312" # Uses: 14254
"\000\000\000\000\000\000\017\241" # Uses: 13743
"1022.266321918.2081536.128.129" # Uses: 10918
"\003\001\000\000" # Uses: 14489
"\024\006\012+\006\001" # Uses: 13694
"1.2.35" # Uses: 13519
"\000\012" # Uses: 14568
"64.48.46.48.0" # Uses: 12189
"24.24.24.24.24.24.24.24.24.24.24.24.24.24.24.24.24.24.24.24.24.2" # Uses: 9628
"\001\000\000\267" # Uses: 13054
"\000\000\000\000\000\000\0208" # Uses: 11961
"\377\377\377\011" # Uses: 12034
"\265\004\000\000\000\000\000\000" # Uses: 11388
"\011\000\000\000" # Uses: 10925
"\001\000\000\000\000\000\000\004" # Uses: 10326
"\006\000\000\000\000\000\000\000" # Uses: 10260
"2978204724022.4398046016128" # Uses: 7955
"\007\003\000\000\000\000\000\000" # Uses: 9603
"+\006\001\004\001\202\332K/\001\014l114.114.114.114.114.114.114.114.114.114.122.114.114." # Uses: 6801
"\012\000\000\000" # Uses: 9632
"\377\311" # Uses: 8356
"\201\000\000\000" # Uses: 7700
"\332K/\001\014\201\25241.65.0.128.0.8.7936.186.11264.0.0.0.71.5888.7936.16256.1" # Uses: 5102
"K/\001\014" # Uses: 7022
"A\002\000\000\000\000\000\000" # Uses: 6224
"\322\006\000\000\000\000\000\000" # Uses: 5895
"\000\000\000\000" # Uses: 5745
"\200\000" # Uses: 5757
"\001\000\000\000\000\000\016E" # Uses: 5073
"\001\000\000\000\000\000\002\023" # Uses: 2837
"M72022409665839012.9223372036854775683.4398046510978.25.33.3.720" # Uses: 1996
"\000\000\000\000\000\000\000T" # Uses: 2655
"\000\000\000\012" # Uses: 2461
"O\003\000\000\000\000\000\000" # Uses: 1793
###### End of recommended dictionary. ######
Done 6999662 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.AWBj2TvQJN corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.9EUEToSZVN corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000-" # Uses: 35691
"\377\377" # Uses: 35817
"U\004\010" # Uses: 36085
"\005\000\000" # Uses: 35845
"\001\000\000\240" # Uses: 35703
"us" # Uses: 35812
"A\000\000\015" # Uses: 35824
"\201\000\000" # Uses: 36134
"\023\000\000\000\000\000\000\000" # Uses: 35513
"\012\000" # Uses: 35927
"T\004\006" # Uses: 35800
"\025\001" # Uses: 36073
"\341\000\000\025" # Uses: 35397
"\000\000\000\000\000\000\000E" # Uses: 35413
">\000\000\000\000\000\000\000" # Uses: 35169
"u(" # Uses: 35237
"\001\000\000\000\000\000\000\032" # Uses: 35079
"califobn\000\013" # Uses: 34752
"U\004\356" # Uses: 34671
"\000\000\000\002" # Uses: 34494
"\177\000" # Uses: 34926
"\015\000" # Uses: 34688
"\003\000\000\300" # Uses: 34483
"\377\377`l" # Uses: 34045
"\027\001\000\000\000\000\000\000" # Uses: 34263
"califo#\021\006\010" # Uses: 33687
"!\000\000\000\000\000\000\000" # Uses: 33710
"\367\377\377\377\377\377\377\177" # Uses: 33357
"\377\377\377\377\377\377\377\032" # Uses: 33576
"_\000\000\017" # Uses: 32980
"@\000\000\015" # Uses: 33100
"c.liforn\000\013" # Uses: 32821
"\000\000\000" # Uses: 33172
"calrn\000\013;\0130" # Uses: 32419
"\375\320" # Uses: 32398
"jp" # Uses: 32233
"?\000\000\000\000\000\000\000" # Uses: 31889
"!\000\000\020" # Uses: 31870
"\001\000\000\000\000\000\000\007" # Uses: 31299
"californ\000\"" # Uses: 30474
"\007\000\000\000\000\000\000\000" # Uses: 30207
"cwwwwwwwww" # Uses: 29193
"\377\377\377\377\377\377\000\200" # Uses: 29193
"\000\000" # Uses: 28270
"Q\004\006" # Uses: 28082
"?\000\000\025" # Uses: 27520
"\240\000\000\005" # Uses: 27455
"\012\000\000\000" # Uses: 27376
"\377\377\377\377\377\377\377\221" # Uses: 27324
"\012\000\000\000\000\000\000\000" # Uses: 26614
"\011\000\000\000" # Uses: 26348
"\000\000\000\000\000\000\000\324" # Uses: 26320
"U\004/" # Uses: 26914
"\377\377\377\011" # Uses: 26497
"\021\000\000\000\000\000\000\000" # Uses: 25982
"c0?????e??" # Uses: 22572
"\000\000\000\000\000\000\000\010" # Uses: 22233
"\010U\004" # Uses: 21537
"\021\000\000 " # Uses: 20824
"A\000\000\036" # Uses: 20211
"U:\006" # Uses: 19605
"@\000\000\032" # Uses: 19443
"\004\000\000\240" # Uses: 19273
"U\004\215" # Uses: 18875
"\014\000\000\000" # Uses: 18452
"\032\000\000@" # Uses: 18282
"\001\000\000\005" # Uses: 18280
"\377\377\377\022" # Uses: 17492
"\377\377\377\377\377\377\377\021" # Uses: 15154
"U\024\006" # Uses: 14978
"\201\000\000\000" # Uses: 14298
"\001\200" # Uses: 13748
"?\000\000\015" # Uses: 10203
"\001\000\000\000\000\000\000@" # Uses: 9863
"\376\377\377\377" # Uses: 8646
"U\0042" # Uses: 6335
"11" # Uses: 2865
"\025\000\000@" # Uses: 381
###### End of recommended dictionary. ######
Done 54703859 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.9EUEToSZVN corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.1cwQXUoY3h corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#32368557	NEW    cov: 712 ft: 1760 corp: 567/77Kb lim: 4580 exec/s: 311236 rss: 42Mb L: 258/2079 MS: 1 PersAutoDict- DE: "\010\000\000\000\000\000\000\000"-
#32473833	NEW    cov: 712 ft: 1761 corp: 568/77Kb lim: 4580 exec/s: 309274 rss: 42Mb L: 87/2079 MS: 1 EraseBytes-
#32492354	REDUCE cov: 712 ft: 1763 corp: 569/77Kb lim: 4580 exec/s: 309450 rss: 42Mb L: 102/2079 MS: 1 InsertByte-
#33257348	NEW    cov: 713 ft: 1764 corp: 570/77Kb lim: 4580 exec/s: 310816 rss: 42Mb L: 420/2079 MS: 4 ChangeASCIIInt-ChangeASCIIInt-ChangeBit-ChangeBinInt-
#33554432	pulse  cov: 713 ft: 1764 corp: 570/77Kb lim: 4580 exec/s: 310689 rss: 42Mb
#33649929	NEW    cov: 713 ft: 1765 corp: 571/78Kb lim: 4580 exec/s: 308714 rss: 42Mb L: 420/2079 MS: 1 CopyPart-
#33770845	NEW    cov: 713 ft: 1766 corp: 572/78Kb lim: 4580 exec/s: 309824 rss: 42Mb L: 420/2079 MS: 1 CopyPart-
#33934776	NEW    cov: 713 ft: 1767 corp: 573/78Kb lim: 4580 exec/s: 308497 rss: 42Mb L: 420/2079 MS: 1 CopyPart-
#34261294	REDUCE cov: 713 ft: 1767 corp: 573/78Kb lim: 4580 exec/s: 308660 rss: 42Mb L: 185/2079 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#34596796	NEW    cov: 713 ft: 1768 corp: 574/79Kb lim: 4580 exec/s: 308899 rss: 42Mb L: 420/2079 MS: 2 ChangeByte-CopyPart-
#34624400	REDUCE cov: 713 ft: 1768 corp: 574/79Kb lim: 4580 exec/s: 309146 rss: 42Mb L: 401/2079 MS: 4 PersAutoDict-CopyPart-PersAutoDict-EraseBytes- DE: "\230\000\000\000\000\000\000\000"-"z\001\000\000\000\000\000\000"-
#34650313	REDUCE cov: 713 ft: 1769 corp: 575/79Kb lim: 4580 exec/s: 309377 rss: 42Mb L: 292/2079 MS: 3 ShuffleBytes-CrossOver-CrossOver-
#34933775	REDUCE cov: 713 ft: 1769 corp: 575/79Kb lim: 4580 exec/s: 309148 rss: 42Mb L: 377/2079 MS: 2 EraseBytes-CMP- DE: "b\001\000\000\000\000\000\000"-
#34987574	REDUCE cov: 713 ft: 1770 corp: 576/79Kb lim: 4580 exec/s: 306908 rss: 42Mb L: 401/2079 MS: 4 ChangeBinInt-InsertRepeatedBytes-ChangeBinInt-EraseBytes-
#35029595	NEW    cov: 713 ft: 1771 corp: 577/80Kb lim: 4580 exec/s: 307277 rss: 42Mb L: 401/2079 MS: 1 ChangeBinInt-
#35850996	NEW    cov: 713 ft: 1772 corp: 578/80Kb lim: 4580 exec/s: 306418 rss: 42Mb L: 401/2079 MS: 1 ChangeBit-
#35923642	NEW    cov: 713 ft: 1773 corp: 579/81Kb lim: 4580 exec/s: 307039 rss: 42Mb L: 401/2079 MS: 1 PersAutoDict- DE: "\000\000\000\000\000\000\0003"-
#35931845	NEW    cov: 713 ft: 1774 corp: 580/81Kb lim: 4580 exec/s: 307109 rss: 42Mb L: 420/2079 MS: 3 CopyPart-CrossOver-CrossOver-
#36054918	NEW    cov: 713 ft: 1775 corp: 581/81Kb lim: 4580 exec/s: 308161 rss: 42Mb L: 401/2079 MS: 3 ChangeBit-ChangeBit-ChangeBit-
#36098536	NEW    cov: 713 ft: 1776 corp: 582/82Kb lim: 4580 exec/s: 305919 rss: 42Mb L: 401/2079 MS: 3 PersAutoDict-ChangeBit-ChangeByte- DE: "\377\377\377\377\377\377\377\006"-
#36164333	NEW    cov: 713 ft: 1777 corp: 583/82Kb lim: 4580 exec/s: 306477 rss: 42Mb L: 401/2079 MS: 2 CMP-ChangeBit- DE: "\353\352\352\351"-
#36267490	NEW    cov: 713 ft: 1778 corp: 584/83Kb lim: 4580 exec/s: 307351 rss: 42Mb L: 401/2079 MS: 2 CrossOver-ChangeBit-
#36516768	NEW    cov: 713 ft: 1779 corp: 585/83Kb lim: 4580 exec/s: 306863 rss: 42Mb L: 401/2079 MS: 3 ChangeBinInt-ChangeBit-ChangeBit-
#36670368	REDUCE cov: 713 ft: 1780 corp: 586/83Kb lim: 4580 exec/s: 305586 rss: 42Mb L: 401/2079 MS: 5 CopyPart-CrossOver-PersAutoDict-ChangeBit-CrossOver- DE: "VUUUUUU\005"-
#36699557	REDUCE cov: 713 ft: 1780 corp: 586/83Kb lim: 4580 exec/s: 305829 rss: 42Mb L: 314/2079 MS: 4 CopyPart-EraseBytes-InsertByte-CMP- DE: "#\001\000\000\000\000\000\000"-
#36927827	DONE   cov: 713 ft: 1780 corp: 586/83Kb lim: 4580 exec/s: 305188 rss: 42Mb
###### Recommended dictionary. ######
"\021\000\000\000" # Uses: 79023
"\377\377\377\377\377\377\377\006" # Uses: 75790
"\001\000\000\000\000\000\000\004" # Uses: 76075
"\010\000\000\000\000\000\000\000" # Uses: 75877
"QNCA" # Uses: 76365
"\377\377\377\377\377\377\377\377" # Uses: 75904
"PN\303G" # Uses: 75567
"\377\377\377\377\377\377\3778" # Uses: 76160
"PNCA" # Uses: 75670
"\000\000\000\000\000\000\000\000" # Uses: 75563
"\377\377\377\377\377\377\377\007" # Uses: 75729
"ONCA" # Uses: 75664
"\007\000\000\000\000\000\000\000" # Uses: 75414
"VUUUUUU\005" # Uses: 75583
"\377\377\377\377" # Uses: 75904
"\000\000\000\000\000\000\000u" # Uses: 75184
"Q\203Af" # Uses: 75718
"\003\367\377\306" # Uses: 75403
"\001\000\000\000\000\000\000\001" # Uses: 75233
"\004\000\000\000\000\000\000\000" # Uses: 75057
"\024\000\000\000\000\000\000\000" # Uses: 75308
"\003\000\000\000\000\000\000\000" # Uses: 74903
"\000\000\000\000\000\000\000;" # Uses: 74642
"\000\000\000\000\000\000\000\010" # Uses: 73908
" PND" # Uses: 74342
"\377\377\377\377\377\377\377\014" # Uses: 73953
"\000\000\000\000\000\000\000~" # Uses: 73581
"\\CNP" # Uses: 73624
"\377\377\377\377\377\377\377\202" # Uses: 73122
"\377M\000\011" # Uses: 72455
"\000\000\000\000\000\000\000P" # Uses: 72374
"\376\377\377\377\377\377\377\377" # Uses: 72104
"\000\000\000\000\000\000\0003" # Uses: 71511
"\020\000\000\000\000\000\000\000" # Uses: 70878
"\347ACN" # Uses: 68674
"2\000\000\000\000\000\000\000" # Uses: 67602
"\001\000\000\000\000\000\000l" # Uses: 64575
"<\000\000\000\000\000\000\000" # Uses: 63587
"\215\001\000\000\000\000\000\000" # Uses: 61481
":\000\000\000\000\000\000\000" # Uses: 61344
"\245\001\000\000\000\000\000\000" # Uses: 57917
"\002\000\000\000" # Uses: 56424
"\032\001\000\000\000\000\000\000" # Uses: 51929
"NCQk" # Uses: 41956
"\377\377\377\377\377\377\000\221" # Uses: 34678
"z\001\000\000\000\000\000\000" # Uses: 34843
"[\001\000\000\000\000\000\000" # Uses: 31634
"\230\000\000\000\000\000\000\000" # Uses: 26183
"b\001\000\000\000\000\000\000" # Uses: 3513
"\353\352\352\351" # Uses: 1360
"#\001\000\000\000\000\000\000" # Uses: 397
###### End of recommended dictionary. ######
Done 36927827 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.1cwQXUoY3h corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.defJCvEivs corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\003" # Uses: 5235
"\003\377\377\377\377\377\377\377" # Uses: 5173
"\001\000\000\000\000\000\0007" # Uses: 5299
"\000\004\000\000\000\000\000\000" # Uses: 5149
"\377\377\377\377\377\377\377\013" # Uses: 5081
"\010\000\000\000\000\000\000\000" # Uses: 5112
"\000\000\000\000\000\000\000\012" # Uses: 5023
"\377\377\377\377\377\377\377\034" # Uses: 5071
"\004\000\000\000\000\000\000\000" # Uses: 5053
"\001\000\000\000\000\000\002\000" # Uses: 4908
"<\000\000\000\000\000\000\000" # Uses: 5066
"S\000\000\000\000\000\000\000" # Uses: 5007
"\014\000\000\000\000\000\000\000" # Uses: 4876
"\006\000\000\000\000\000\000\000" # Uses: 4932
"\001\000\000\000\000\000\000\004" # Uses: 4976
"\232\003\000\000\000\000\000\000" # Uses: 4790
"\032\000\000\000\000\000\000\000" # Uses: 4811
"\001\000\000\000\000\000\000\254" # Uses: 4825
"\377\377\377\377\377\377\377B" # Uses: 4735
"x\000\000\000\000\000\000\000" # Uses: 4803
"\024\000\000\000\000\000\000\000" # Uses: 4758
"\000\000\000\000\000\000\000\033" # Uses: 4729
"\001\000\000\000\000\000\000\003" # Uses: 4660
":\000\000\000\000\000\000\000" # Uses: 4690
"\000\000\000\000\000\000\000\231" # Uses: 4665
"\000\003" # Uses: 4724
"\001\000\000\000\000\000\000!" # Uses: 4529
"\001\000\000\000\000\000\000v" # Uses: 4590
"\000\000\000\000\000\000\000L" # Uses: 4500
"\002\000" # Uses: 4487
"VUUUUUUU" # Uses: 4325
"\000\020\000\000\000\000\000\000" # Uses: 4369
"\001\000\000\000\000\000\000=" # Uses: 4374
"\200\377\377\377\377\377\377\370" # Uses: 4463
"\377\377\377\377\377\377\377\230" # Uses: 4308
"\377\007\000\000\000\000\000\000" # Uses: 4340
"\001\000\000\000\000\000\000\020" # Uses: 4175
"\001\000\000\000\000\000\006\241" # Uses: 4162
"\025\000\000\000\000\000\000\000" # Uses: 4178
"\000\000\000\000\000\000\000\010" # Uses: 4170
"\031\000\000\000\000\000\000\000" # Uses: 4004
"\001\000\000\000\000\000\000\033" # Uses: 4119
"\007\000\000\000\000\000\000\000" # Uses: 4082
"\000\000\000\000\000\000\000Q" # Uses: 4035
"\000\000\000\000\000\000\000." # Uses: 3890
"\377\377\377\002" # Uses: 3794
"\000\000\000\000\000\000\0000" # Uses: 3638
"\214\000\000\000\000\000\000\000" # Uses: 3593
"\001\000\000\000\000\000\000a" # Uses: 3481
"\377\377\377\377\377\377\001\000" # Uses: 3414
"W\000\000\000\000\000\000\000" # Uses: 3433
"\001\000\000\000\000\000\000\016" # Uses: 3026
"~\377\377\377\377\377\377\377" # Uses: 3088
"#\000\000\000\000\000\000\000" # Uses: 2994
"\000\000\000\000\000\000\000@" # Uses: 2890
"\377\377\377\377\377\377\377\007" # Uses: 2732
"\377\377\377\377\377\377\377\003" # Uses: 2596
"\000\000\000\000\000\000\000\014" # Uses: 2537
"\377\377\377\377\377\377\377\006" # Uses: 2261
"\001\000\000\000\000\000\000u" # Uses: 2170
"\001\000\000\000\000\000\000\037" # Uses: 2159
"\000\000\000\000\000\000\020\000" # Uses: 1774
"\367\377\377\377\377\377\377\177" # Uses: 1656
"N\001\000\000\000\000\000\000" # Uses: 1603
"TUUUUUUU" # Uses: 1411
"\377\377\377\377\377\377\377\037" # Uses: 1334
"@\000\000\000\000\000\000\000" # Uses: 1191
"\377\377\377\377\377\377\377\010" # Uses: 1187
"A\000\000\000\000\000\000\000" # Uses: 631
"\377\001\000\000\000\000\000\000" # Uses: 559
"\377\377\377\377\377\377\3770" # Uses: 494
"\377\377\377\377\377\377\377\011" # Uses: 523
"c\000\000\000\000\000\000\000" # Uses: 356
"*\252\252\252\252\252\252\253" # Uses: 242
"\001\000\000\000\000\000\000\260" # Uses: 226
"(\000\000\000\000\000\000\000" # Uses: 189
"\001\000\000\000\000\000 \000" # Uses: 62
"\204\000\000\000\000\000\000\000" # Uses: 71
###### End of recommended dictionary. ######
Done 11503917 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.defJCvEivs corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.Cj67lrqcc2 corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\004" # Uses: 4630
"A\000\000\016" # Uses: 4601
"\011\001" # Uses: 4677
"\304$\\\340 \322b\223\3069\3704W\322\244\002\032Q\232C" # Uses: 4557
"\377\377\377\006" # Uses: 4570
"\000\000\000\000\000\000\000\002" # Uses: 4530
"~\377\377\377\377\377\377\377" # Uses: 4435
"\032\000\000`" # Uses: 4530
"\000\000\000\000\000\000\014\273" # Uses: 4347
"\316\001" # Uses: 4426
" \000\000\020" # Uses: 4361
"\377\377\377\377\377\377\377\177" # Uses: 4231
"\000\000\000\000\000\000\000\006" # Uses: 4287
"\370\377\377\377" # Uses: 4415
"\020\000\000\000\000\000\000\000" # Uses: 4310
"\001\000\000\000\000\000\001\022" # Uses: 4229
"\001\000\000\237" # Uses: 4219
"m\004\000\000" # Uses: 4170
"\003\000\000\000\000\000\000\000" # Uses: 4109
"\377\017" # Uses: 3974
"G\000\000\000\000\000\000\000" # Uses: 4028
"\271\000\000\000\000\000\000\000" # Uses: 3972
"\001\000\000\000\000\000\002\362" # Uses: 4068
"\316\014\000\000\000\000\000\000" # Uses: 3864
"\001\000\000\000\000\000\000\016" # Uses: 4014
"\263\270\311\233\210a\370\027\221\324]\376:\000\353\226Y\233\252\346" # Uses: 3963
"\000\003" # Uses: 3901
"\006\000\000\000\000\000\000\000" # Uses: 3879
"A\000\000\000\000\000\000\000" # Uses: 3840
"p\000\000\000\000\000\000\000" # Uses: 3625
"\377\377\377\377\377\377\002\000" # Uses: 3693
"\037\000\000\020" # Uses: 3690
"\003\254" # Uses: 3692
"\004\000\000\000" # Uses: 3606
"\263\001\000\000\000\000\000\000" # Uses: 3552
"\377\377\377\377\377\377\000\021" # Uses: 3648
"\001\000\000\000\000\000\000\013" # Uses: 3546
"\000\000\000\014" # Uses: 3492
"\376\377\377\377" # Uses: 3543
"\376\377\377\377\377\377\377\377" # Uses: 3267
"\001\000\000\000\000\000\017\241" # Uses: 2949
"\030\000\000\000" # Uses: 2998
"[\001\000\000\000\000\000\000" # Uses: 2846
"\000\000\000\035" # Uses: 2794
"\002\000\000\000" # Uses: 2747
"\377\377\377\377\377\377\004\372" # Uses: 2663
"\000\002" # Uses: 2580
">\000\000\000\000\000\000\000" # Uses: 2299
"\377\377\000\017" # Uses: 2348
"\007\000\000\000\000\000\000\000" # Uses: 2338
" \000\000\000\000\000\000\000" # Uses: 2237
"\001\000\000\000\000\000\001\023" # Uses: 2279
"\022\001\000\000\000\000\000\000" # Uses: 2159
"\377\377\377\003" # Uses: 1826
"\377\377\377\374" # Uses: 1871
"\317\001\000\000\000\000\000\000" # Uses: 1696
"\377\377\377\371" # Uses: 1687
"_\000\000\032" # Uses: 1605
"\000\000\001\017" # Uses: 1591
"\021\000\000 " # Uses: 1506
"\004\000\000\240" # Uses: 1386
"%\007\000\000" # Uses: 1437
"\000\000\000\000\000\000\007\365" # Uses: 1374
"\335\002\000\000\000\000\000\000" # Uses: 1413
"\315\001" # Uses: 1085
"\361\013\000\000\000\000\000\000" # Uses: 846
"test intermediac tea" # Uses: 830
"\010\001\000\000\000\000\000\000" # Uses: 872
"\002\257" # Uses: 706
"\000\000\000\000\000\000\001\310" # Uses: 644
"\002\000\000\240" # Uses: 609
"\035\227\015\000\000\000\000\000" # Uses: 467
"`\005\000\000\000\000\000\000" # Uses: 479
"\001\000\000\000\000\000\005\354" # Uses: 450
"\001\000\001\315" # Uses: 420
"\221\001\000\000\000\000\000\000" # Uses: 374
"N\005\000\000\000\000\000\000" # Uses: 325
"\000\232" # Uses: 202
###### End of recommended dictionary. ######
Done 14006462 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.Cj67lrqcc2 corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.QBFU8R3ZP6 corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\002\000\000\000" # Uses: 24905
"U\035 " # Uses: 24823
"\010\006" # Uses: 24951
"\317\377\377\202" # Uses: 24923
"U\035#" # Uses: 24620
"\024\000\000\000\000\000\000\000" # Uses: 24475
"*\206H\206\367\015\001\011\017" # Uses: 24314
"\377\027" # Uses: 24872
"\010\000\000\000\000\000\000\000" # Uses: 24131
"u\035#" # Uses: 24764
"+\006\001\005\005\007\001\001" # Uses: 24537
"U\035%" # Uses: 24843
"\001\000\000\002" # Uses: 24544
"*\206H" # Uses: 25026
"\377\377\377\177" # Uses: 24829
"Z\000\000\000\000\000\000\000" # Uses: 23835
"\000\000\000\000\000\000\000\200" # Uses: 24445
"\377\377\377\003" # Uses: 24506
"\001\000\000\001" # Uses: 24328
"+\006\001" # Uses: 24897
"\011\000\000 " # Uses: 24582
"\001\000\000\000\000\000\000\002" # Uses: 23921
"U\035\027" # Uses: 24818
"\000\000\000\000\000\000\000Z" # Uses: 24297
"\027\000" # Uses: 24674
"\326\001\000\000" # Uses: 24772
"\372\377\377\377" # Uses: 24788
"\030\000" # Uses: 24415
"\013\000" # Uses: 24354
"\003\000\000\000\000\000\000\000" # Uses: 24102
"\035U%" # Uses: 24799
"\374\377\377\377" # Uses: 24525
"\200\000\000\000" # Uses: 24522
"\377\377\377\377\377\377\003C" # Uses: 23990
"\377\377\377\377" # Uses: 24267
"\003\000\000\200" # Uses: 24363
" \000\000\020" # Uses: 24489
"\001\013" # Uses: 24682
"C\000\000\000\000\000\000\000" # Uses: 23728
"[\000\000\000\000\000\000\000" # Uses: 23880
"!\000\000\025" # Uses: 24177
"\001\000\000\000\000\000\000-" # Uses: 23821
"\001\000\000\000\000\000\000T" # Uses: 23728
"\005\000\000\000" # Uses: 24242
"\377\377\377\377\377\377\377;" # Uses: 23659
"\377\013" # Uses: 24486
",\000\000\000\000\000\000\000" # Uses: 23699
"\000\000\000\000\000\000\000\010" # Uses: 23617
"\377\015" # Uses: 24185
"R\035\037" # Uses: 24200
"\001\000\000\000\000\000\000\013" # Uses: 23311
"\377\377\377\377\377\377\377=" # Uses: 22834
"\000\000\000\000\000\000\000\025" # Uses: 22215
"\377\377\377\377\377\377\377\177" # Uses: 22147
"\377\001" # Uses: 22578
"\004\000\000\000" # Uses: 22250
"\001\252\252\252\252\252\252\252" # Uses: 21694
"U\015#" # Uses: 21897
"\311\000" # Uses: 21658
"\000\000\000\240" # Uses: 19479
"\000\000\000\374" # Uses: 19623
"\001\000\000\237" # Uses: 19260
"\000\000\000\000\000\000\000L" # Uses: 18740
"\007\000\000\000\000\000\000\000" # Uses: 18424
"\000\200" # Uses: 18344
"\021\000\000 " # Uses: 18177
"\001\000\000\000\000\000\000\004" # Uses: 17645
"]\035%" # Uses: 17865
"]\035\021" # Uses: 17467
"\327\002" # Uses: 15508
"\377\377\000\335" # Uses: 13906
"\007\000\000\000" # Uses: 10646
"+\006\002" # Uses: 10692
"\001\272" # Uses: 9372
"\010\000\000`" # Uses: 9423
"\375\377\377\377" # Uses: 1819
"U'\023" # Uses: 1696
"\001\225" # Uses: 1429
###### End of recommended dictionary. ######
Done 28601551 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.QBFU8R3ZP6 corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.hyLlCAONzm corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 122
```
"\006\000\000\000\000\000\000\000" # Uses: 39253
"\377\377\3779" # Uses: 39224
"\000\000\000\000\000\000\000\001" # Uses: 39478
"\376\320" # Uses: 39852
"\201\000" # Uses: 39653
"\000\000\000\000\000\000\000\003" # Uses: 39295
"\377\377\377n" # Uses: 39537
"\377\377\377\377\377\377\000u" # Uses: 39097
"\000\000\000\000\000\000\000\000" # Uses: 39344
"\200\000" # Uses: 39463
"\001\000\000\000\000\000\000c" # Uses: 39602
"\005\000\000\000\000\000\000\000" # Uses: 39175
"\000\000\000\000" # Uses: 39557
"\257\000\000\000\000\000\000\000" # Uses: 39870
"H\000" # Uses: 39779
"\001\000\000\000\000\000\000\004" # Uses: 39652
"\377\377\377\377\377\377\377I" # Uses: 39640
"\177\000\000\000" # Uses: 39850
"\000\000\000\000\000\000\000\201" # Uses: 39339
"|\001\000\000\000\000\000\000" # Uses: 39176
"\036\000\000\200" # Uses: 39108
"\011\000\000\000\000\000\000\000" # Uses: 39448
"\377\377\374\320" # Uses: 39330
"\376\377\000\000" # Uses: 39372
"\377\377\377\377\377\377\377\025" # Uses: 39578
"\377\377\377\377\377\377\377\002" # Uses: 39441
"\000\000\000\000\000\000\000\303" # Uses: 38861
"\000\000\375\320" # Uses: 39168
"\201\000\000\000" # Uses: 39374
"\001\000\000\000\000\000\000\005" # Uses: 39414
"\003\000\000\000\000\000\000\000" # Uses: 39356
" \000\000\024" # Uses: 39537
"\001\000\000\000\000\000?\377" # Uses: 39297
"\000\000\000\200" # Uses: 39117
"\375\320" # Uses: 39238
"\004\000\000\000\000\000\000\000" # Uses: 39380
"\377\177" # Uses: 39569
"\001\000\000\000\000\000\000\001" # Uses: 38731
"S\000" # Uses: 38975
"\014\000\000\000\000\000\000\000" # Uses: 38907
"\001\000\000T" # Uses: 39290
"\377\377\377\377\377\377\377\223" # Uses: 39078
"\377\377\377\377\377\377\377\017" # Uses: 39019
"\377\377\377\377\377\377\377\242" # Uses: 38738
"\001\200" # Uses: 38953
"x\000\000\000\000\000\000\000" # Uses: 38755
"\001\026" # Uses: 38845
"\000\000\000\000\000\000\000\210" # Uses: 38774
"\377\377\377*" # Uses: 38844
"\377\377\377\377\377\377\377k" # Uses: 38970
"\001\000\000\000" # Uses: 38340
"\177\000" # Uses: 38381
"\370\001\000\000\000\000\000\000" # Uses: 37935
"\000\000\000\000\000\000\000;" # Uses: 37824
"\022\000\000 " # Uses: 37874
"\301\001\000\000\000\000\000\000" # Uses: 38225
"s\000\000\000" # Uses: 38260
"0\001\000\000\000\000\000\000" # Uses: 37616
"l\000" # Uses: 37818
"k\000\000\000\000\000\000\000" # Uses: 37632
"@\000\000\005" # Uses: 37444
"C\000" # Uses: 37832
"\000\000\000\000\000\000\000\212" # Uses: 36786
"\001\000\000\000\000\000\000a" # Uses: 37121
"\012\000\000\000\000\000\000\000" # Uses: 37653
"\377\377\377\005" # Uses: 37098
"\377\377\377H" # Uses: 37025
"d\000\000\000" # Uses: 37011
"\234\000\000\000\000\000\000\000" # Uses: 37279
"\000\024" # Uses: 37160
"\376\377\377\377\377\377\377\377" # Uses: 36612
"@\000\000\032" # Uses: 33639
"\001\000\000\000\000\000\000\015" # Uses: 33812
"fffffff\006" # Uses: 27276
"\000\000\000\000\000\000\000\013" # Uses: 26036
"\000\000\000\000\000\000\000\321" # Uses: 26294
"\317\375" # Uses: 21830
"\254\002\000\000\000\000\000\000" # Uses: 322
###### End of recommended dictionary. ######
Done 37034314 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.hyLlCAONzm corpus/parse_name`
```

