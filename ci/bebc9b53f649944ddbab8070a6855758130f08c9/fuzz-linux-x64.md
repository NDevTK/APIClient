# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: bebc9b53f649944ddbab8070a6855758130f08c9
run: https://github.com/NDevTK/APIClient/actions/runs/50675687743 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 17
```
  Downloaded crossbeam-deque v0.8.6
  Downloaded tempfile v3.27.0
  Downloaded thiserror-impl v2.0.18
  Downloaded crossbeam-epoch v0.9.18
  Downloaded toml_parser v1.1.2+spec-1.1.0
  Downloaded serde_derive v1.0.228
  Downloaded bitflags v2.11.1
  Downloaded serde v1.0.228
  Downloaded serde_core v1.0.228
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded hashbrown v0.17.1
  Downloaded serde_json v1.0.150
  Downloaded winnow v1.0.3
  Downloaded rayon v1.12.0
  Downloaded syn v2.0.117
  Downloaded rustix v1.1.4
  Downloaded linux-raw-sys v0.12.1
  Downloaded libc v0.2.186
  Downloaded clap_builder v4.6.0
  Downloaded anyhow v1.0.102
  Downloaded semver v1.0.28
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
   Compiling anstyle v1.0.14
   Compiling rayon-core v1.13.0
   Compiling serde v1.0.228
   Compiling serde_json v1.0.150
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle-query v1.1.5
   Compiling thiserror v2.0.18
   Compiling colorchoice v1.0.5
   Compiling rustix v1.1.4
   Compiling camino v1.2.2
   Compiling getrandom v0.4.2
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling clap_lex v1.1.0
   Compiling winnow v1.0.3
   Compiling anyhow v1.0.102
   Compiling linux-raw-sys v0.12.1
   Compiling strsim v0.11.1
   Compiling heck v0.5.0
   Compiling itoa v1.0.18
   Compiling memchr v2.8.0
   Compiling current_platform v0.2.0
   Compiling cfg-if v1.0.4
   Compiling bitflags v2.11.1
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling clap_builder v4.6.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling either v1.16.0
   Compiling fastrand v2.4.1
   Compiling once_cell v1.21.4
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling tempfile v3.27.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling clap v4.6.1
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 16.44s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.AWNfV5NoEc corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 195
```
"\000\017" # Uses: 218
"T\007\000\000\000\000\000\000" # Uses: 193
"\376\377\377\377\377\377\377\037" # Uses: 216
"\011\000\000\000\000\000\000\000" # Uses: 233
"\003\000" # Uses: 181
"\377\001" # Uses: 188
"\000\000\000\000\000\000\014\014" # Uses: 205
"\000\000\010_" # Uses: 189
"\377\201\204A" # Uses: 183
"\031\000\000\000\000\000\000\000" # Uses: 202
"\251\000\000\000\000\000\000\000" # Uses: 184
"\377\377\377\027" # Uses: 193
"\000\000\000\000\000\000\000:" # Uses: 169
"\037\"\000\000\000\000\000\000" # Uses: 199
"\001\000\000!" # Uses: 177
"\377\002" # Uses: 160
"\001\000\000\000\000\000\000\012" # Uses: 153
"\000\000\000\000\000\000\002x" # Uses: 192
"\001\000" # Uses: 158
"\001\000\000\000\000\000,e" # Uses: 174
" \000\000\000" # Uses: 190
"\264\002\000\000\000\000\000\000" # Uses: 159
"\003\000\000\000\000\000\000\000" # Uses: 152
"\036\000" # Uses: 140
"\001\012" # Uses: 172
"\377\377\377\004" # Uses: 140
"\036\377\377\377\377\377\377\377" # Uses: 165
"\001@" # Uses: 161
"\377\377\000\000" # Uses: 139
"\377\377\013n" # Uses: 169
"\000\000\000\000\000\000\002\313" # Uses: 157
"\331\017\000\000\000\000\000\000" # Uses: 152
"\021\000\000\000" # Uses: 152
"\251\005\000\000" # Uses: 149
"\000\000\000\000\000\000\001\271" # Uses: 149
"\233\004\000\000\000\000\000\000" # Uses: 132
"\377\000\000\000" # Uses: 127
"\000\000\000\000\000\000\001H" # Uses: 117
"\014\000\000\000" # Uses: 138
"\001\000\000\350" # Uses: 128
"\013\000" # Uses: 127
"\001\000\000\000\000\377\375\305" # Uses: 98
"\377\377\377\021" # Uses: 115
"\001\000\000\006" # Uses: 99
"\350\374" # Uses: 105
"\001\000\000\000\000\000\002\317" # Uses: 94
"\377\377\007\000" # Uses: 105
"\377\377\377\377\377\377\000\034" # Uses: 95
"\000\000\000\036" # Uses: 95
"\377\377\377\005" # Uses: 79
"\000\000\000\001" # Uses: 58
"=x\212\000" # Uses: 75
"\311\035\000\000" # Uses: 70
"\001\004" # Uses: 74
"r\205\212\000" # Uses: 59
"f\002" # Uses: 58
"\000\017?\017" # Uses: 58
"\001\000\000\000\000\006'j" # Uses: 58
"\377\006" # Uses: 43
"\001\000\000\000\000\000\000\005" # Uses: 45
"\030\010\000\000" # Uses: 48
"\020\000\000\000\000\000\000\000" # Uses: 46
"\004\000\000\000\000\000\000\000" # Uses: 42
"\001\000\000\000\000\000\000\006" # Uses: 36
"\000\000\000\000\000\000\001\212" # Uses: 33
"\001\000\000\000\000\000\000H" # Uses: 22
"\001\000\000\000\000\000\000\244" # Uses: 24
"\005\000\000\000\000\000\000\000" # Uses: 30
"3\017" # Uses: 25
"\377\016" # Uses: 35
"\023\000" # Uses: 15
">\000\000\000" # Uses: 15
"\377\020" # Uses: 10
"\376\377\377\377\377\377\377\017" # Uses: 7
"\016\221" # Uses: 6
"\366\002\000\000\000\000\000\000" # Uses: 8
"\010\000\000\000\000\000\000\000" # Uses: 0
"\352\001\000\000\000\000\000\000" # Uses: 1
###### End of recommended dictionary. ######
Done 489539 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.AWNfV5NoEc corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.WaprTp6AwN corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\001" # Uses: 1853
"\000\000\000\026" # Uses: 1714
"+\006\377" # Uses: 1770
"\007\000\000\000" # Uses: 1783
"\000\006" # Uses: 1769
"\001\000\000\000\000\000\003\240" # Uses: 1821
"\021\000\000 " # Uses: 1821
"\000\002" # Uses: 1770
"\004\000" # Uses: 1789
"\001\000\000\000\000\000\003\230" # Uses: 1845
"\001\000\000\000\000\000\000\013" # Uses: 1739
"\000\346" # Uses: 1761
"\177\000\000\000" # Uses: 1738
"\377\025" # Uses: 1830
"\021\235\000\000\000\000\000\000" # Uses: 1676
"A\000\000\000\000\000\000\000" # Uses: 1763
"0\015\006\013*\206H\206\367\015\001\001\013\005\000" # Uses: 1777
"\303\012\000\000\000\000\000\000" # Uses: 1703
"\373\377\377\377" # Uses: 1715
"R\035#" # Uses: 1697
"\001\000\000\000\000\000\003\270" # Uses: 1774
"\005\000\000\000" # Uses: 1694
"\207\002\000\000" # Uses: 1691
"A\000\000\017" # Uses: 1617
"\257\233:p\206E\010\255\002\315\374\375FH\202}Fc1\333" # Uses: 1640
"\377\377\377\377\377\377\377\025" # Uses: 1573
"\000\000\000\000\000\000\000\002" # Uses: 1582
"\027\000" # Uses: 1629
"\013\000\000\000" # Uses: 1490
"!\001\000\000" # Uses: 1533
"\251\252\252\252\252\252\252\002" # Uses: 1509
"\376\377\377\377\377\377\377\377" # Uses: 1545
"\377\017" # Uses: 1409
"\006\000\000\200" # Uses: 1398
"\200\377\377\377\377\377\377\371" # Uses: 1368
"/\011\000\000" # Uses: 1326
"\377\377\377\377\377\377\377\177" # Uses: 1403
"@\000\000\000\000\000\000\000" # Uses: 1391
"\021\000" # Uses: 1334
"_\000\000\011" # Uses: 1338
"\001\004" # Uses: 1242
"\000\000\000\375" # Uses: 1124
"VD\035\014\272GZ}$\253\254\023\226%\377\206\320\010\205\214" # Uses: 1191
"U\035\327" # Uses: 1203
"\030\000" # Uses: 1145
"\376\377\377\374" # Uses: 1161
"\004\000\000\000\000\000\000\000" # Uses: 1141
"\377\377\377\011" # Uses: 1143
"\001\000\000\000" # Uses: 1106
"\377\377\377\377\377\377\002\236" # Uses: 1049
"\001\000\000\003" # Uses: 1041
"\377\377\377\377\377\377\377\350" # Uses: 1050
"\377\377\377\377\377\377\377\010" # Uses: 931
"\000\000\000\376" # Uses: 912
"\000\021" # Uses: 811
"U+\017" # Uses: 856
"%\002\000\000\000\000\000\000" # Uses: 817
"\032\000\000\200" # Uses: 815
"\033\000\000\000\000\000\000\000" # Uses: 750
"?\356Qi:$\011\322&<\244\010\"\037\015w}\325\347;" # Uses: 577
"\371\377\377\377" # Uses: 626
"n{\310%\021\021\214\2677\350Z\270;\365%\241\006}\246\241" # Uses: 610
"\023\000" # Uses: 552
"0\015\006\011*\206H\206\367\015\001\001\013`\000" # Uses: 551
"\012\000" # Uses: 456
"\024\000\000\000" # Uses: 427
"?\000\000\000\000\000\000\000" # Uses: 391
"\006\000\000\000" # Uses: 392
"\000\000\000\000\000\000\000\010" # Uses: 432
"\215\002\000\000\000\000\000\000" # Uses: 356
"\014\000\000\000" # Uses: 372
"\377\377\377\003" # Uses: 333
"\001*" # Uses: 259
"0\202\003\2000\202\002h\240\003\002\001\002\002\024`\224\322\360a\033\224X\204\253\361d\336q\011\357(\036#\3270\015\006\011*\206H\206\367\015\001\001\013\005\0000\0171\0150\013\006\003U\004\003\014\004R" # Uses: 184
"\001\000\000\000\000\000\002\214" # Uses: 139
"\000\000\000\000" # Uses: 100
"0\015\367\011\206\026H*\206\006\001\001\013\005\000" # Uses: 96
"\000\000\000\010" # Uses: 33
###### End of recommended dictionary. ######
Done 3876373 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.WaprTp6AwN corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.qfm9sMsJvj corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#35987948	REDUCE cov: 451 ft: 852 corp: 226/8971b lim: 4096 exec/s: 654326 rss: 42Mb L: 10/134 MS: 4 ChangeBit-EraseBytes-ChangeBit-ChangeBit-
#36226346	REDUCE cov: 451 ft: 852 corp: 226/8970b lim: 4096 exec/s: 646899 rss: 42Mb L: 4/134 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#37291449	REDUCE cov: 451 ft: 852 corp: 226/8969b lim: 4096 exec/s: 654235 rss: 42Mb L: 66/134 MS: 3 EraseBytes-ChangeBinInt-PersAutoDict- DE: "\000\000\000\000"-
#37472930	REDUCE cov: 451 ft: 852 corp: 226/8968b lim: 4096 exec/s: 646085 rss: 42Mb L: 65/134 MS: 1 EraseBytes-
#43755468	NEW    cov: 451 ft: 853 corp: 227/9060b lim: 4096 exec/s: 653066 rss: 42Mb L: 92/134 MS: 3 ChangeByte-ChangeByte-CrossOver-
#45043256	REDUCE cov: 451 ft: 853 corp: 227/9059b lim: 4096 exec/s: 652800 rss: 42Mb L: 64/134 MS: 3 ChangeByte-CrossOver-EraseBytes-
#45193572	REDUCE cov: 451 ft: 853 corp: 227/9056b lim: 4096 exec/s: 645622 rss: 42Mb L: 61/134 MS: 1 EraseBytes-
#46635549	REDUCE cov: 451 ft: 853 corp: 227/9053b lim: 4096 exec/s: 647715 rss: 42Mb L: 8/134 MS: 2 EraseBytes-ChangeBinInt-
#46659930	REDUCE cov: 451 ft: 853 corp: 227/9052b lim: 4096 exec/s: 648054 rss: 42Mb L: 7/134 MS: 1 EraseBytes-
#46923466	REDUCE cov: 451 ft: 853 corp: 227/9051b lim: 4096 exec/s: 651714 rss: 42Mb L: 6/134 MS: 1 EraseBytes-
#47267563	REDUCE cov: 451 ft: 853 corp: 227/9048b lim: 4096 exec/s: 647500 rss: 42Mb L: 12/134 MS: 2 ChangeBit-CrossOver-
#48405585	REDUCE cov: 451 ft: 853 corp: 227/9047b lim: 4096 exec/s: 645407 rss: 42Mb L: 11/134 MS: 2 ChangeByte-EraseBytes-
#50711643	REDUCE cov: 451 ft: 853 corp: 227/9046b lim: 4096 exec/s: 650149 rss: 42Mb L: 3/134 MS: 3 CopyPart-ChangeBinInt-EraseBytes-
#51988420	REDUCE cov: 451 ft: 853 corp: 227/9045b lim: 4096 exec/s: 649855 rss: 42Mb L: 11/134 MS: 2 ChangeBit-EraseBytes-
#54679400	REDUCE cov: 451 ft: 853 corp: 227/9044b lim: 4096 exec/s: 643287 rss: 42Mb L: 10/134 MS: 5 PersAutoDict-ShuffleBytes-EraseBytes-CrossOver-ChangeBinInt- DE: "\001\000\000\000"-
#54743271	REDUCE cov: 451 ft: 853 corp: 227/9043b lim: 4096 exec/s: 644038 rss: 42Mb L: 9/134 MS: 1 EraseBytes-
#55609268	REDUCE cov: 451 ft: 853 corp: 227/9042b lim: 4096 exec/s: 646619 rss: 42Mb L: 8/134 MS: 2 ShuffleBytes-EraseBytes-
#56280976	REDUCE cov: 451 ft: 853 corp: 227/9037b lim: 4096 exec/s: 646907 rss: 42Mb L: 9/134 MS: 3 ChangeBinInt-EraseBytes-ChangeByte-
#57101865	REDUCE cov: 451 ft: 853 corp: 227/9035b lim: 4096 exec/s: 648884 rss: 42Mb L: 10/134 MS: 4 EraseBytes-ShuffleBytes-InsertByte-ChangeBinInt-
#57555883	REDUCE cov: 451 ft: 853 corp: 227/9033b lim: 4096 exec/s: 646695 rss: 42Mb L: 8/134 MS: 3 CopyPart-CopyPart-EraseBytes-
#59316551	REDUCE cov: 451 ft: 853 corp: 227/9032b lim: 4096 exec/s: 644745 rss: 42Mb L: 7/134 MS: 3 CopyPart-ChangeBit-EraseBytes-
#62593990	REDUCE cov: 451 ft: 853 corp: 227/9029b lim: 4096 exec/s: 645298 rss: 42Mb L: 9/134 MS: 4 ChangeByte-ChangeByte-EraseBytes-ChangeBinInt-
#65978973	REDUCE cov: 451 ft: 853 corp: 227/9028b lim: 4096 exec/s: 646852 rss: 42Mb L: 10/134 MS: 3 CopyPart-ChangeBit-EraseBytes-
#67108864	pulse  cov: 451 ft: 853 corp: 227/9028b lim: 4096 exec/s: 645277 rss: 42Mb
#67340392	REDUCE cov: 451 ft: 853 corp: 227/9023b lim: 4096 exec/s: 641337 rss: 42Mb L: 87/134 MS: 4 InsertByte-ChangeBinInt-CrossOver-EraseBytes-
#72640189	REDUCE cov: 451 ft: 853 corp: 227/9021b lim: 4096 exec/s: 642833 rss: 42Mb L: 4/134 MS: 2 EraseBytes-CrossOver-
#77159514	DONE   cov: 451 ft: 853 corp: 227/9021b lim: 4096 exec/s: 637681 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 136916
"\001\000\000\000" # Uses: 135759
"\377\377\377\377" # Uses: 136290
"\001\000\000\000\000\000\000\012" # Uses: 127664
"\037\000\000\020" # Uses: 136035
"\022\000\000\000\000\000\000\000" # Uses: 127214
"*\225" # Uses: 136652
"\377\377\377\377\377\377\377\377" # Uses: 127804
"\377\377\377\377\377\377\377\020" # Uses: 128316
"\001\000\000\002" # Uses: 135901
"\003*" # Uses: 136737
" \000\000\020" # Uses: 136457
"\000\000%;" # Uses: 135979
"\002\000\000\000" # Uses: 136085
"\000\000\000\000\000\000\000\000" # Uses: 127314
"\020\000\000\200" # Uses: 135599
"\377\034" # Uses: 136834
"\001\000\000\000\000\000\0002" # Uses: 127680
"\001\000\000\000\000\000\000\004" # Uses: 128493
"\000\000\000\000" # Uses: 135788
"\377\377\377\377\377\377\377\035" # Uses: 127684
"\377\377\377\377\377\377\377X" # Uses: 127598
"\003\000\000\000\000\000\000\000" # Uses: 127337
"\377\377\377\377\377\377\377\\" # Uses: 128077
"\000\000\000\014" # Uses: 136338
"\377\377\377\377\377\377\377]" # Uses: 127235
"\001\000\000\000\000\000\000\000" # Uses: 127729
"\377\377\377\377\377\377\377\003" # Uses: 127007
"\200\000\000\001" # Uses: 135996
"*\003" # Uses: 136463
"\377\000" # Uses: 136466
"-\000\000\000\000\000\000\000" # Uses: 127613
"\336\003" # Uses: 136511
"\014\002" # Uses: 136207
"\000\000\000\000\000\000\0008" # Uses: 127377
"(\003" # Uses: 137082
"\376\377\377\377\377\377\377\377" # Uses: 127884
"*B" # Uses: 137024
"!\000\000\015" # Uses: 135552
"*A" # Uses: 135707
"\377\377\377\377\377/1\024" # Uses: 126684
"*\004" # Uses: 136342
"\004\000\000\000" # Uses: 135059
"\377\377\377\377\377\377\377\206" # Uses: 125383
"\0140" # Uses: 133916
"\201\000\000\036" # Uses: 133475
"\000\000\000\021" # Uses: 131667
"\002\014" # Uses: 131536
"\002\0040&0\355\377\377\377\377\3770\001\001\000\000\000\357*0\000\377\377\377\377\377\377X\377\377\377\377.c\003\000\000\000\000\000\000\000" # Uses: 103563
"\001\000" # Uses: 108233
###### End of recommended dictionary. ######
Done 77159514 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.qfm9sMsJvj corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.DG9hgXFXqu corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\373" # Uses: 6108
"\200\000\000\000" # Uses: 6137
"\006\000\000\200" # Uses: 5999
"\001\000\000\000\377\377\377\376" # Uses: 6053
"\000\271" # Uses: 6027
"\001\000\000\200" # Uses: 6028
"\000\000\000\000\000\000\000\010" # Uses: 5988
"\377\377\377\013" # Uses: 6076
"\376\377\377\376" # Uses: 6040
"\231\000\000\000" # Uses: 5946
"\353\000\000\000\000\000\000\000" # Uses: 6080
"\376\377\377\362" # Uses: 5906
"\212\000" # Uses: 5951
"\000\201" # Uses: 5972
"\000\000\000\200" # Uses: 5909
"\013\000\000\000" # Uses: 5858
"U\035+" # Uses: 5825
"\237\000\000\003" # Uses: 5901
"\037\000\000\000" # Uses: 5738
"U\035\017" # Uses: 5788
"\023\000\000\000\000\000\000\000" # Uses: 5651
"\377\377\377\377\377\377\377\000" # Uses: 5679
"\377\377\377\016" # Uses: 5677
"\377\377\377\362" # Uses: 5637
"\002\000\000\000\000\000\000\000" # Uses: 5536
"\024\000" # Uses: 5680
"\352\000\000\000\000\000\000\000" # Uses: 5482
"\214\031\007\000\000\000\000\000" # Uses: 5639
"\005\000\000\000\000\000\000\000" # Uses: 5599
"\377\377\377\376" # Uses: 5563
"K\000\000\000\000\000\000\000" # Uses: 5656
"\377\377\377\237" # Uses: 5542
"8\000\000\000\000\000\000\000" # Uses: 5429
"\001\000\000\000\000\000\001\360" # Uses: 5473
"\377\377\377\357" # Uses: 5446
"\004\000\000\000" # Uses: 5387
"\000\000\000\000\000\000\000\024" # Uses: 5446
"\377\377\377\377\377\377\3771" # Uses: 5397
"\014\000\000\000\000\000\000\000" # Uses: 5327
"\017\000" # Uses: 5394
"\365\377\377\377" # Uses: 5210
"@\000\000\032" # Uses: 5282
"0\000\000\000\000\000\000\000" # Uses: 5200
"\000\006" # Uses: 5074
"\003\000" # Uses: 5261
"\000\200" # Uses: 5177
"\031\000\000\000\000\000\000\000" # Uses: 4913
"\375\377\377\377" # Uses: 4814
"\011\000\000\000\000\000\000\000" # Uses: 4916
"\000\013" # Uses: 4858
"\241\000\000\000" # Uses: 4905
"\000\000\000\000\000\000\000\006" # Uses: 4824
"\000\000\000\000\000\000\001h" # Uses: 4926
"\376\377\377\357" # Uses: 4854
"\244\000\000\000\000\000\000\000" # Uses: 4731
".\001\000\000" # Uses: 4811
"\376\377\377\377" # Uses: 4838
"\015\000\000\000\000\000\000\000" # Uses: 4701
"\222\000\000\000\000\000\000\000" # Uses: 4608
"U\035\021" # Uses: 4393
"\023\007\000\000\000\000\000\000" # Uses: 4219
"1\0350\033\006\003U\004\003\014\024test interm\001\000\000\000\000\000\000\000a" # Uses: 4129
"\317\001" # Uses: 4041
"\377\377\377\004" # Uses: 3313
" \000\000\020" # Uses: 3297
"http://examrle.com/foo.crl" # Uses: 3160
"\375\320" # Uses: 2966
"\201\000\000\000" # Uses: 2978
"\000\000\200" # Uses: 2587
"U\035\203" # Uses: 2536
"\001\000\000\000\000\000\000\011" # Uses: 2473
"\000\000\000\000\000\000\001\277" # Uses: 2359
"\001\000\000\000\000\000\001\330" # Uses: 2319
"U\035w" # Uses: 2374
",\000\000\000" # Uses: 2011
"\377\004" # Uses: 2011
"\0033333333" # Uses: 2073
"1\0350\033\006\003U\004\003\014\024test int@rmediate ca" # Uses: 1099
###### End of recommended dictionary. ######
Done 10560001 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.DG9hgXFXqu corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.jMuqYivdk8 corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000m" # Uses: 8247
"\001\000\000\000\000\000\000F" # Uses: 8143
"\000\024" # Uses: 8039
"SequenceW1IKHguC\302\201" # Uses: 7927
"\000\027" # Uses: 7936
"\000\000\000\000\000\000\000\013" # Uses: 8034
"\001\000\000\000\000\010W\260" # Uses: 7670
"\376\377\377\377\377\377\377\377" # Uses: 7665
"\377\377\377\377\377\377\377O" # Uses: 7801
"\264\000\000\000\000\000\000\000" # Uses: 7710
"S\000\000\000\000\000\000\000" # Uses: 7536
"Reuqence" # Uses: 7553
"\001\000\000\000\000\000M1" # Uses: 7578
"\377\377\377\366" # Uses: 7491
"9v\325fx*\000\000" # Uses: 7340
"3\000\000\000\000\000\000\000" # Uses: 7518
"\236\377\377\377" # Uses: 7547
"\377\377\377\004" # Uses: 7112
"\377\377\377\020" # Uses: 7132
"VersZon" # Uses: 7049
"\000\000\000\000\000\000\000|" # Uses: 7053
"\377\377\377\377\377\377\377\003" # Uses: 6907
"\377\377\377\021" # Uses: 7007
"\000\000\000\001" # Uses: 6877
"5\001\000\000\000\000\000\000" # Uses: 6842
"\001\000\001\000" # Uses: 6801
"\003\000\000\000\000\000\000\000" # Uses: 6941
"ContentType" # Uses: 6892
"\377\377\377y" # Uses: 6818
"\036\000" # Uses: 6724
"\377\377\015\356" # Uses: 6694
"\357U\022\204qR2\336\222\342F\303#2\223b\2612I;\261kX\236GuR\013\353\207\032V" # Uses: 6847
"\031\000\000\000" # Uses: 6603
"\341\000\000\000\000\000\000\000" # Uses: 6628
"Blocke+" # Uses: 6645
"\377\377\377\377\377\377\377\026" # Uses: 6583
"\204\000\000\000\000\000\000\000" # Uses: 6648
"\001\000\000\000\000\000\000e" # Uses: 6252
"\004\000" # Uses: 6143
"\377\377\377\376" # Uses: 6223
"\017\000\000\000" # Uses: 6225
"Blocked" # Uses: 5946
"\001\000*xf\320\260\362" # Uses: 6004
"\006\000\000\000" # Uses: 6124
"Vezsion" # Uses: 5622
"V\000" # Uses: 5785
"\177\377\377\377\377\377\377\377" # Uses: 5241
"O\000\000\000\000\000\000\000" # Uses: 5215
"\001\000\000\000\000\000\000\004" # Uses: 5242
"\377\377\377T" # Uses: 5195
"\377\377\377\377\377\377\377\004" # Uses: 4827
"\313\314\314\014" # Uses: 4882
"\024\000\000\000" # Uses: 4890
"~\377\377\377\377\377\377\377" # Uses: 4844
"\030\000\000\000\000\000\000\000" # Uses: 4795
"NueParents" # Uses: 4645
"Num" # Uses: 4482
"Blts" # Uses: 4124
"\012\000" # Uses: 3585
"\004\000\000\000\000\000\000\000" # Uses: 3434
"\001\000\000\014" # Uses: 3465
"\177\000\000\000\000\000\000\000" # Uses: 3256
"\024\000\000\000\000\000\000\000" # Uses: 3287
"\001\000\000\000\000\000\000>" # Uses: 2849
"\001\000\000\000\000\000\001\010" # Uses: 2693
"\377\377\377\377\377\377\377\360" # Uses: 2312
"1\003\000\000\000\000\000\000" # Uses: 2132
"DeltaFro" # Uses: 1986
"\000\000\000\000\000\000\000\023" # Uses: 1893
"\377\002" # Uses: 1863
"NumPRren" # Uses: 1935
"\377\377\377\177\000\000\000\000" # Uses: 1605
"\001\000\000\003" # Uses: 1679
"\326\241\204C\323H\333\231O\223L\315\216c]\203:'\254\036V\370\257\257|\227\313OC\352\266\213" # Uses: 1039
"\011\000" # Uses: 956
"F\001\000\000\000\000\000\000" # Uses: 498
"SEs" # Uses: 477
"Del7Oaqom" # Uses: 462
###### End of recommended dictionary. ######
Done 24028682 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.jMuqYivdk8 corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.H9kYYoMoTI corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\376\320" # Uses: 2468
"A\000\000\007" # Uses: 2405
"\004\000" # Uses: 2433
"\000\000\000\000\000\000\000:" # Uses: 2408
"\377\377\374\320" # Uses: 2455
"\375\320" # Uses: 2393
"\006\000\000\000\000\000\000\000" # Uses: 2347
"\177\000" # Uses: 2325
"\024\000\000\000\000\000\000\000" # Uses: 2244
"\004\000\000@" # Uses: 2245
"\377\377\377\377\377\377\377\001" # Uses: 2161
"\001\000\000\000\000\000\003N" # Uses: 2173
"\000\00003" # Uses: 2229
"31\000\000" # Uses: 2198
"~\000\000\000\000\000\000\000" # Uses: 2245
"\034\000\000\000\000\000\000\000" # Uses: 2110
"\000\200" # Uses: 2171
"B\002" # Uses: 2141
"\001\000\000\033" # Uses: 2091
"\017\000" # Uses: 2135
"\375\377" # Uses: 2098
"\010\036" # Uses: 2071
"-1" # Uses: 2099
"\000\000\000\000\000\000\0001" # Uses: 2074
"\027\000\000\000\000\000\000\000" # Uses: 1973
"\377\377\377\377\377\377\3771" # Uses: 1945
"\004\007" # Uses: 2077
"\034\000\000\300" # Uses: 1985
"\001\000\0002" # Uses: 1963
"\000\000\000\000\000\000\000/" # Uses: 1894
",\000\000\000\000\000\000\000" # Uses: 1830
"\001\016\000\000" # Uses: 1821
"~\377\377\377\377\377\377\377" # Uses: 1764
"\015\000\000\000\000\000\000\000" # Uses: 1768
"\321\375" # Uses: 1772
"\001\000\317\317" # Uses: 1714
"\377\377\377\377\377\377\377\006" # Uses: 1643
"\0110\000\001" # Uses: 1718
"6\000\000\000\000\000\000\000" # Uses: 1588
"\377\377\377\377\377\377\377\016" # Uses: 1514
"2\000\000\000\000\000\000\000" # Uses: 1426
"\357\375\000\000" # Uses: 1413
"\000\000\375\320" # Uses: 1349
"\177\377\377\377\377\377\377\377" # Uses: 1341
"\000\000\000\000\000\000\000(" # Uses: 1395
"/\000\000\000\000\000\000\000" # Uses: 1339
"53\000\000" # Uses: 1379
"\000\000\000\000\000\000\000\200" # Uses: 1305
"\023\000\000\000\000\000\000\000" # Uses: 1246
"\201\000\000\000" # Uses: 1266
"\000\000\000\000\000\000\0003" # Uses: 1242
"\017\000\000\000\000\000\000\000" # Uses: 1278
"\000\000\000\000\000\000\002I" # Uses: 1231
"\300\037\377\201" # Uses: 1157
"\001\271" # Uses: 1084
"\377\377\377\377\377\377\377\002" # Uses: 1005
"\377\377\377\377\377\377\377_" # Uses: 969
"\001\000\000\000\000\000\000\020" # Uses: 1020
"\001\011" # Uses: 963
"\000\000\000\000\000\000\000)" # Uses: 888
"\000\007" # Uses: 666
"e\000\000\000\000\000\000\000" # Uses: 605
"\004\000\000\000\000\000\000\000" # Uses: 597
"\347\245\000\000" # Uses: 586
"\377\377\377\011" # Uses: 579
"0\017" # Uses: 442
"\\\005\000\000" # Uses: 451
"\001\000\000\000\000\000\000 " # Uses: 442
":0" # Uses: 356
"\021\000" # Uses: 260
"&\000\000\000\000\000\000\000" # Uses: 214
"33" # Uses: 189
"\000\303" # Uses: 143
"\032\000\000\000" # Uses: 126
"\000\001" # Uses: 127
"\376\376" # Uses: 120
"\300\000\000\031" # Uses: 93
"F\002\000\000" # Uses: 76
###### End of recommended dictionary. ######
Done 5354644 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.H9kYYoMoTI corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.GwftkzguQt corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 66
```
#1918440	REDUCE cov: 2102 ft: 13568 corp: 3332/415Kb lim: 603 exec/s: 29975 rss: 42Mb L: 12/570 MS: 1 EraseBytes-
#1918692	REDUCE cov: 2102 ft: 13568 corp: 3332/414Kb lim: 603 exec/s: 29518 rss: 42Mb L: 403/570 MS: 2 InsertByte-EraseBytes-
#1918763	REDUCE cov: 2102 ft: 13568 corp: 3332/414Kb lim: 603 exec/s: 29519 rss: 42Mb L: 68/570 MS: 1 EraseBytes-
#1919089	REDUCE cov: 2102 ft: 13568 corp: 3332/414Kb lim: 603 exec/s: 29524 rss: 42Mb L: 88/570 MS: 1 EraseBytes-
#1919271	REDUCE cov: 2102 ft: 13568 corp: 3332/414Kb lim: 603 exec/s: 29527 rss: 42Mb L: 81/570 MS: 2 CopyPart-EraseBytes-
#1919359	REDUCE cov: 2102 ft: 13568 corp: 3332/414Kb lim: 603 exec/s: 29528 rss: 42Mb L: 20/570 MS: 3 PersAutoDict-ChangeBit-EraseBytes- DE: "\3775"-
#1919411	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29529 rss: 42Mb L: 341/570 MS: 2 ChangeByte-CopyPart-
#1919907	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29537 rss: 42Mb L: 84/570 MS: 1 EraseBytes-
#1920053	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29539 rss: 42Mb L: 135/570 MS: 1 EraseBytes-
#1920170	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29541 rss: 42Mb L: 224/570 MS: 2 CMP-EraseBytes- DE: "\000\000\000\000\000\000\000\004"-
#1920286	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29542 rss: 42Mb L: 6/570 MS: 1 EraseBytes-
#1920345	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29543 rss: 42Mb L: 31/570 MS: 4 EraseBytes-InsertRepeatedBytes-ChangeBinInt-EraseBytes-
#1920401	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29544 rss: 42Mb L: 28/570 MS: 1 EraseBytes-
#1920738	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29549 rss: 42Mb L: 31/570 MS: 2 ChangeBinInt-EraseBytes-
#1920769	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29550 rss: 42Mb L: 208/570 MS: 1 EraseBytes-
#1921061	REDUCE cov: 2102 ft: 13570 corp: 3333/415Kb lim: 603 exec/s: 29554 rss: 42Mb L: 126/570 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\002A"-
#1921127	NEW    cov: 2102 ft: 13571 corp: 3334/415Kb lim: 603 exec/s: 29555 rss: 42Mb L: 547/570 MS: 1 CopyPart-
#1921308	REDUCE cov: 2102 ft: 13571 corp: 3334/415Kb lim: 603 exec/s: 29558 rss: 42Mb L: 11/570 MS: 1 EraseBytes-
#1921462	NEW    cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29560 rss: 42Mb L: 362/570 MS: 4 ChangeBinInt-InsertByte-EraseBytes-CopyPart-
#1921559	REDUCE cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29562 rss: 42Mb L: 35/570 MS: 2 ChangeBinInt-EraseBytes-
#1921571	REDUCE cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29562 rss: 42Mb L: 53/570 MS: 2 ChangeASCIIInt-EraseBytes-
#1922182	REDUCE cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29572 rss: 42Mb L: 77/570 MS: 1 EraseBytes-
#1922439	REDUCE cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29575 rss: 42Mb L: 28/570 MS: 2 ChangeASCIIInt-EraseBytes-
#1922475	REDUCE cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29576 rss: 42Mb L: 14/570 MS: 1 EraseBytes-
#1922541	REDUCE cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29577 rss: 42Mb L: 130/570 MS: 1 EraseBytes-
#1922553	REDUCE cov: 2102 ft: 13572 corp: 3335/416Kb lim: 603 exec/s: 29577 rss: 42Mb L: 20/570 MS: 2 CMP-EraseBytes- DE: "lc"-
#1922840	NEW    cov: 2102 ft: 13573 corp: 3336/416Kb lim: 603 exec/s: 29582 rss: 42Mb L: 459/570 MS: 2 ChangeBit-PersAutoDict- DE: "ol"-
#1922922	REDUCE cov: 2102 ft: 13573 corp: 3336/416Kb lim: 603 exec/s: 29583 rss: 42Mb L: 118/570 MS: 2 ChangeBinInt-EraseBytes-
#1922997	REDUCE cov: 2102 ft: 13573 corp: 3336/416Kb lim: 603 exec/s: 29584 rss: 42Mb L: 136/570 MS: 5 ShuffleBytes-CopyPart-EraseBytes-InsertByte-CopyPart-
#1923008	REDUCE cov: 2102 ft: 13574 corp: 3337/416Kb lim: 603 exec/s: 29584 rss: 42Mb L: 314/570 MS: 1 CopyPart-
#1923304	REDUCE cov: 2102 ft: 13574 corp: 3337/416Kb lim: 603 exec/s: 29589 rss: 42Mb L: 125/570 MS: 1 EraseBytes-
#1923350	REDUCE cov: 2102 ft: 13574 corp: 3337/416Kb lim: 603 exec/s: 29590 rss: 42Mb L: 451/570 MS: 1 EraseBytes-
#1923906	REDUCE cov: 2102 ft: 13574 corp: 3337/416Kb lim: 603 exec/s: 29598 rss: 42Mb L: 15/570 MS: 1 EraseBytes-
#1924522	REDUCE cov: 2102 ft: 13574 corp: 3337/416Kb lim: 603 exec/s: 29608 rss: 42Mb L: 170/570 MS: 1 EraseBytes-
#1924763	REDUCE cov: 2102 ft: 13574 corp: 3337/416Kb lim: 603 exec/s: 29611 rss: 42Mb L: 133/570 MS: 1 EraseBytes-
#1924970	NEW    cov: 2102 ft: 13575 corp: 3338/417Kb lim: 603 exec/s: 29614 rss: 42Mb L: 580/580 MS: 2 InsertRepeatedBytes-CopyPart-
#1925137	REDUCE cov: 2102 ft: 13575 corp: 3338/417Kb lim: 603 exec/s: 29617 rss: 42Mb L: 120/580 MS: 2 ChangeBit-EraseBytes-
#1925238	REDUCE cov: 2102 ft: 13575 corp: 3338/417Kb lim: 603 exec/s: 29619 rss: 42Mb L: 64/580 MS: 1 EraseBytes-
#1925380	REDUCE cov: 2102 ft: 13575 corp: 3338/417Kb lim: 603 exec/s: 29621 rss: 42Mb L: 256/580 MS: 2 ShuffleBytes-EraseBytes-
#1925762	NEW    cov: 2102 ft: 13578 corp: 3339/417Kb lim: 603 exec/s: 29627 rss: 42Mb L: 502/580 MS: 2 ShuffleBytes-CopyPart-
#1925844	REDUCE cov: 2102 ft: 13578 corp: 3339/417Kb lim: 603 exec/s: 29628 rss: 42Mb L: 77/580 MS: 2 ShuffleBytes-EraseBytes-
#1926013	REDUCE cov: 2102 ft: 13578 corp: 3339/417Kb lim: 603 exec/s: 29630 rss: 42Mb L: 34/580 MS: 4 CMP-InsertRepeatedBytes-CopyPart-EraseBytes- DE: "@\000\000\000\000\000\000\000"-
#1926021	REDUCE cov: 2102 ft: 13578 corp: 3339/417Kb lim: 603 exec/s: 29631 rss: 42Mb L: 73/580 MS: 3 PersAutoDict-CMP-EraseBytes- DE: "\001\000\000\000\000\000\000j"-"cc0"-
	NEW_FUNC[1/1]: 0x56395924f861
#1926187	REDUCE cov: 2107 ft: 13588 corp: 3340/417Kb lim: 603 exec/s: 29633 rss: 42Mb L: 21/580 MS: 1 ChangeBit-
#1926244	REDUCE cov: 2107 ft: 13588 corp: 3340/417Kb lim: 603 exec/s: 29634 rss: 42Mb L: 57/580 MS: 2 ChangeBinInt-EraseBytes-
#1926252	REDUCE cov: 2107 ft: 13590 corp: 3341/417Kb lim: 603 exec/s: 29634 rss: 42Mb L: 207/580 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#1926299	REDUCE cov: 2107 ft: 13590 corp: 3341/417Kb lim: 603 exec/s: 29635 rss: 42Mb L: 383/580 MS: 2 ChangeByte-EraseBytes-

thread '<unnamed>' (5257) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5257== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 2 InsertRepeatedBytes-CopyPart-; base unit: f16b8c344ae09a923ee76fd916df44d675f3f1cf
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-8bb9862660f6b1a02cec3204f247898002289751

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-8bb9862660f6b1a02cec3204f247898002289751

Output of `std::fmt::Debug`:

	[49, 50, 55, 46, 48, 46, 48, 32, 49, 46, 32, 45, 108, 48, 46, 48, 42, 42, 195, 179, 76, 46, 0, 0, 0, 0, 99, 97, 46, 116, 99, 97, 46, 116, 99, 115, 116, 49, 50, 55, 46, 48, 120, 0, 53, 46, 120, 110, 45, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 0, 0, 0, 0, 116, 45, 71, 112, 114, 71, 71, 71, 71, 71, 71, 71, 71, 71, 103, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 0, 0, 0, 0, 116, 45, 71, 112, 114, 71, 71, 71, 71, 71, 71, 71, 71, 71, 103, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 46, 125, 0, 3, 3, 48, 3, 3, 55, 3]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-8bb9862660f6b1a02cec3204f247898002289751

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-8bb9862660f6b1a02cec3204f247898002289751

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.GwftkzguQt corpus/dns_hosts_parse`
```
reasons:
```
17387-#1926252	REDUCE cov: 2107 ft: 13590 corp: 3341/417Kb lim: 603 exec/s: 29634 rss: 42Mb L: 207/580 MS: 3 ChangeBit-ChangeByte-EraseBytes-
17388-#1926299	REDUCE cov: 2107 ft: 13590 corp: 3341/417Kb lim: 603 exec/s: 29635 rss: 42Mb L: 383/580 MS: 2 ChangeByte-EraseBytes-
17389-
17390:thread '<unnamed>' (5257) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
17391-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
17392-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
17393-==5257== ERROR: libFuzzer: deadly signal
17394-NOTE: libFuzzer has rudimentary signal handlers.
17395-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
17396-SUMMARY: libFuzzer: deadly signal
17397-MS: 2 InsertRepeatedBytes-CopyPart-; base unit: f16b8c344ae09a923ee76fd916df44d675f3f1cf
17398-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-8bb9862660f6b1a02cec3204f247898002289751
17399-
17400-────────────────────────────────────────────────────────────────────────────────
17401-
17402-Failing input:
17403-
17404-	artifacts/dns_hosts_parse/crash-8bb9862660f6b1a02cec3204f247898002289751
17405-
17406-Output of `std::fmt::Debug`:
17407-
17408-	[49, 50, 55, 46, 48, 46, 48, 32, 49, 46, 32, 45, 108, 48, 46, 48, 42, 42, 195, 179, 76, 46, 0, 0, 0, 0, 99, 97, 46, 116, 99, 97, 46, 116, 99, 115, 116, 49, 50, 55, 46, 48, 120, 0, 53, 46, 120, 110, 45, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 0, 0, 0, 0, 116, 45, 71, 112, 114, 71, 71, 71, 71, 71, 71, 71, 71, 71, 103, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 0, 0, 0, 0, 116, 45, 71, 112, 114, 71, 71, 71, 71, 71, 71, 71, 71, 71, 103, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 46, 125, 0, 3, 3, 48, 3, 3, 55, 3]
17409-
17410-Reproduce with:
17411-
17412-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-8bb9862660f6b1a02cec3204f247898002289751
17413-
17414-Minimize test case with:
17415-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.iRMtRB14T5 corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#256	REDUCE cov: 38 ft: 47 corp: 14/293b lim: 35 exec/s: 0 rss: 42Mb L: 17/35 MS: 2 ChangeBinInt-EraseBytes-
#275	NEW    cov: 38 ft: 49 corp: 15/328b lim: 35 exec/s: 0 rss: 42Mb L: 35/35 MS: 4 CrossOver-ChangeByte-InsertByte-CrossOver-
#446	NEW    cov: 39 ft: 50 corp: 16/331b lim: 35 exec/s: 0 rss: 42Mb L: 3/35 MS: 1 EraseBytes-
#452	NEW    cov: 40 ft: 51 corp: 17/335b lim: 35 exec/s: 0 rss: 42Mb L: 4/35 MS: 1 EraseBytes-
#458	REDUCE cov: 40 ft: 51 corp: 17/334b lim: 35 exec/s: 0 rss: 42Mb L: 2/35 MS: 1 EraseBytes-
#474	REDUCE cov: 41 ft: 52 corp: 18/335b lim: 35 exec/s: 0 rss: 42Mb L: 1/35 MS: 1 EraseBytes-
#484	REDUCE cov: 41 ft: 52 corp: 18/322b lim: 35 exec/s: 0 rss: 42Mb L: 17/35 MS: 5 ChangeByte-ChangeByte-ChangeBit-CopyPart-EraseBytes-
#526	REDUCE cov: 42 ft: 53 corp: 19/337b lim: 35 exec/s: 0 rss: 42Mb L: 15/35 MS: 2 ShuffleBytes-EraseBytes-
#529	REDUCE cov: 42 ft: 53 corp: 19/331b lim: 35 exec/s: 0 rss: 42Mb L: 29/35 MS: 3 ChangeBit-CrossOver-CopyPart-
#569	REDUCE cov: 42 ft: 53 corp: 19/330b lim: 35 exec/s: 0 rss: 42Mb L: 10/35 MS: 5 ChangeBinInt-PersAutoDict-EraseBytes-EraseBytes-CrossOver- DE: "\000\000\000\000\000\000\000\000"-
#580	REDUCE cov: 42 ft: 53 corp: 19/328b lim: 35 exec/s: 0 rss: 42Mb L: 15/35 MS: 1 EraseBytes-
#770	REDUCE cov: 43 ft: 54 corp: 20/340b lim: 35 exec/s: 0 rss: 42Mb L: 12/35 MS: 5 PersAutoDict-EraseBytes-EraseBytes-ChangeBinInt-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#779	REDUCE cov: 43 ft: 54 corp: 20/336b lim: 35 exec/s: 0 rss: 42Mb L: 13/35 MS: 4 EraseBytes-CrossOver-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#1504	REDUCE cov: 43 ft: 54 corp: 20/335b lim: 40 exec/s: 0 rss: 42Mb L: 12/35 MS: 5 ShuffleBytes-EraseBytes-ChangeByte-ChangeBit-InsertByte-
#1866	REDUCE cov: 43 ft: 54 corp: 20/334b lim: 40 exec/s: 0 rss: 42Mb L: 18/35 MS: 2 ChangeBinInt-EraseBytes-
#1873	NEW    cov: 44 ft: 55 corp: 21/358b lim: 40 exec/s: 0 rss: 42Mb L: 24/35 MS: 2 ShuffleBytes-EraseBytes-
#1916	REDUCE cov: 44 ft: 55 corp: 21/357b lim: 40 exec/s: 0 rss: 42Mb L: 12/35 MS: 3 ChangeBit-EraseBytes-CopyPart-
#2051	REDUCE cov: 44 ft: 55 corp: 21/356b lim: 40 exec/s: 0 rss: 42Mb L: 26/35 MS: 5 ChangeBinInt-InsertByte-CopyPart-CopyPart-EraseBytes-
#2129	REDUCE cov: 44 ft: 55 corp: 21/354b lim: 40 exec/s: 0 rss: 42Mb L: 24/35 MS: 3 ChangeByte-CrossOver-EraseBytes-
#3321	REDUCE cov: 44 ft: 55 corp: 21/353b lim: 50 exec/s: 0 rss: 42Mb L: 23/35 MS: 2 ChangeBinInt-EraseBytes-
#3582	REDUCE cov: 44 ft: 55 corp: 21/350b lim: 50 exec/s: 0 rss: 42Mb L: 20/35 MS: 1 EraseBytes-
#3628	REDUCE cov: 44 ft: 55 corp: 21/345b lim: 50 exec/s: 0 rss: 42Mb L: 18/35 MS: 1 EraseBytes-
#4434	REDUCE cov: 44 ft: 55 corp: 21/343b lim: 55 exec/s: 0 rss: 42Mb L: 16/35 MS: 1 EraseBytes-
#4477	REDUCE cov: 44 ft: 55 corp: 21/341b lim: 55 exec/s: 0 rss: 42Mb L: 22/35 MS: 3 PersAutoDict-ChangeByte-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#5838	REDUCE cov: 44 ft: 55 corp: 21/339b lim: 65 exec/s: 0 rss: 42Mb L: 20/35 MS: 1 EraseBytes-
#7139	REDUCE cov: 44 ft: 55 corp: 21/335b lim: 77 exec/s: 0 rss: 42Mb L: 31/34 MS: 1 EraseBytes-
#7783	REDUCE cov: 44 ft: 55 corp: 21/333b lim: 83 exec/s: 0 rss: 42Mb L: 18/34 MS: 4 ChangeByte-CMP-ChangeBinInt-EraseBytes- DE: "\001\000\000\000"-
#11599	REDUCE cov: 44 ft: 55 corp: 21/332b lim: 119 exec/s: 0 rss: 42Mb L: 17/34 MS: 1 EraseBytes-
#11702	REDUCE cov: 44 ft: 58 corp: 22/391b lim: 119 exec/s: 0 rss: 42Mb L: 59/59 MS: 3 InsertRepeatedBytes-EraseBytes-InsertRepeatedBytes-
#12274	NEW    cov: 44 ft: 61 corp: 23/435b lim: 119 exec/s: 0 rss: 42Mb L: 44/59 MS: 2 ShuffleBytes-EraseBytes-
#12416	REDUCE cov: 44 ft: 61 corp: 23/434b lim: 119 exec/s: 0 rss: 42Mb L: 58/58 MS: 2 InsertByte-EraseBytes-
#13293	REDUCE cov: 44 ft: 61 corp: 23/426b lim: 125 exec/s: 0 rss: 42Mb L: 16/58 MS: 2 InsertByte-EraseBytes-
#13366	REDUCE cov: 44 ft: 61 corp: 23/417b lim: 125 exec/s: 0 rss: 42Mb L: 25/58 MS: 3 CrossOver-ChangeByte-EraseBytes-
#13382	REDUCE cov: 44 ft: 61 corp: 23/411b lim: 125 exec/s: 0 rss: 42Mb L: 19/58 MS: 1 EraseBytes-
#13433	REDUCE cov: 44 ft: 61 corp: 23/397b lim: 125 exec/s: 0 rss: 42Mb L: 30/58 MS: 1 CrossOver-
#14949	REDUCE cov: 44 ft: 61 corp: 23/392b lim: 138 exec/s: 0 rss: 42Mb L: 24/58 MS: 1 EraseBytes-
#16900	REDUCE cov: 44 ft: 61 corp: 23/390b lim: 152 exec/s: 0 rss: 42Mb L: 18/58 MS: 1 EraseBytes-
#20822	REDUCE cov: 44 ft: 61 corp: 23/383b lim: 187 exec/s: 0 rss: 42Mb L: 51/51 MS: 2 CopyPart-EraseBytes-
#20903	REDUCE cov: 44 ft: 61 corp: 23/382b lim: 187 exec/s: 0 rss: 42Mb L: 16/51 MS: 1 EraseBytes-
#20911	REDUCE cov: 44 ft: 61 corp: 23/379b lim: 187 exec/s: 0 rss: 42Mb L: 15/51 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#21278	REDUCE cov: 44 ft: 61 corp: 23/375b lim: 187 exec/s: 0 rss: 42Mb L: 47/47 MS: 2 CopyPart-EraseBytes-
#23009	REDUCE cov: 44 ft: 61 corp: 23/374b lim: 201 exec/s: 0 rss: 42Mb L: 17/47 MS: 1 EraseBytes-
#24000	REDUCE cov: 44 ft: 61 corp: 23/372b lim: 208 exec/s: 0 rss: 42Mb L: 13/47 MS: 1 CrossOver-
#24285	REDUCE cov: 44 ft: 61 corp: 23/370b lim: 208 exec/s: 0 rss: 42Mb L: 45/45 MS: 5 ChangeBinInt-CopyPart-CMP-CMP-EraseBytes- DE: "\001\000"-"\000\000"-
#25661	NEW    cov: 44 ft: 64 corp: 24/486b lim: 215 exec/s: 0 rss: 42Mb L: 116/116 MS: 1 InsertRepeatedBytes-
#26147	REDUCE cov: 44 ft: 64 corp: 24/483b lim: 215 exec/s: 0 rss: 42Mb L: 13/116 MS: 1 EraseBytes-
#26188	REDUCE cov: 44 ft: 64 corp: 24/470b lim: 215 exec/s: 0 rss: 42Mb L: 103/103 MS: 1 EraseBytes-
#26339	REDUCE cov: 44 ft: 64 corp: 24/452b lim: 215 exec/s: 0 rss: 42Mb L: 85/85 MS: 1 EraseBytes-
#30830	REDUCE cov: 44 ft: 64 corp: 24/450b lim: 257 exec/s: 0 rss: 42Mb L: 83/83 MS: 1 EraseBytes-
#33737	REDUCE cov: 44 ft: 64 corp: 24/446b lim: 281 exec/s: 0 rss: 42Mb L: 79/79 MS: 2 ChangeByte-EraseBytes-
#43074	REDUCE cov: 44 ft: 64 corp: 24/444b lim: 369 exec/s: 0 rss: 42Mb L: 77/77 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#65035	REDUCE cov: 44 ft: 64 corp: 24/442b lim: 585 exec/s: 0 rss: 42Mb L: 29/77 MS: 1 EraseBytes-
#95394	REDUCE cov: 44 ft: 64 corp: 24/441b lim: 882 exec/s: 0 rss: 42Mb L: 29/77 MS: 4 ShuffleBytes-ChangeBit-InsertByte-EraseBytes-
#98361	REDUCE cov: 44 ft: 64 corp: 24/440b lim: 909 exec/s: 0 rss: 42Mb L: 15/77 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#100649	REDUCE cov: 44 ft: 64 corp: 24/438b lim: 927 exec/s: 0 rss: 42Mb L: 14/77 MS: 3 EraseBytes-EraseBytes-CopyPart-
#125751	REDUCE cov: 44 ft: 64 corp: 24/436b lim: 1176 exec/s: 0 rss: 42Mb L: 22/77 MS: 2 EraseBytes-CrossOver-
#213991	REDUCE cov: 44 ft: 64 corp: 24/435b lim: 2046 exec/s: 0 rss: 42Mb L: 28/77 MS: 5 ChangeByte-InsertByte-CrossOver-EraseBytes-CrossOver-
#214342	REDUCE cov: 44 ft: 64 corp: 24/432b lim: 2046 exec/s: 0 rss: 42Mb L: 25/77 MS: 1 EraseBytes-
#214918	REDUCE cov: 44 ft: 64 corp: 24/430b lim: 2046 exec/s: 0 rss: 42Mb L: 23/77 MS: 1 EraseBytes-
#229331	REDUCE cov: 44 ft: 64 corp: 24/428b lim: 2188 exec/s: 0 rss: 42Mb L: 21/77 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#249708	REDUCE cov: 44 ft: 64 corp: 24/425b lim: 2386 exec/s: 0 rss: 42Mb L: 19/77 MS: 2 InsertByte-EraseBytes-
#278004	REDUCE cov: 44 ft: 64 corp: 24/424b lim: 2661 exec/s: 0 rss: 42Mb L: 18/77 MS: 1 EraseBytes-
#344501	REDUCE cov: 44 ft: 64 corp: 24/423b lim: 3321 exec/s: 0 rss: 42Mb L: 17/77 MS: 2 ShuffleBytes-EraseBytes-
#1145429	REDUCE cov: 44 ft: 64 corp: 24/417b lim: 4096 exec/s: 0 rss: 42Mb L: 27/77 MS: 3 ChangeByte-CrossOver-EraseBytes-
#1359807	REDUCE cov: 44 ft: 64 corp: 24/415b lim: 4096 exec/s: 0 rss: 42Mb L: 25/77 MS: 3 ChangeBit-EraseBytes-PersAutoDict- DE: "\001\000"-
#3015040	REDUCE cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 3015040 rss: 42Mb L: 23/77 MS: 2 EraseBytes-CrossOver-
#4194304	pulse  cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 2097152 rss: 42Mb
#8388608	pulse  cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 2097152 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 2097152 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 1973790 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 1973790 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 1945184 rss: 42Mb
#235245027	DONE   cov: 44 ft: 64 corp: 24/413b lim: 4096 exec/s: 1944173 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\000" # Uses: 5297550
"\001\000\000\000" # Uses: 5447981
"\001\000" # Uses: 5525676
"\000\000" # Uses: 5521597
###### End of recommended dictionary. ######
Done 235245027 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.iRMtRB14T5 corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.PfvjdjwmHV corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#32693755	REDUCE cov: 247 ft: 680 corp: 118/11039b lim: 4096 exec/s: 359272 rss: 42Mb L: 179/659 MS: 1 EraseBytes-
#32993952	REDUCE cov: 247 ft: 680 corp: 118/11036b lim: 4096 exec/s: 358629 rss: 42Mb L: 36/659 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\013"-
#33004105	REDUCE cov: 247 ft: 680 corp: 118/11028b lim: 4096 exec/s: 358740 rss: 42Mb L: 28/659 MS: 3 EraseBytes-ChangeBit-CrossOver-
#33046096	REDUCE cov: 247 ft: 680 corp: 118/11026b lim: 4096 exec/s: 359196 rss: 42Mb L: 26/659 MS: 1 EraseBytes-
#33554432	pulse  cov: 247 ft: 680 corp: 118/11026b lim: 4096 exec/s: 356962 rss: 42Mb
#33699152	REDUCE cov: 247 ft: 680 corp: 118/11025b lim: 4096 exec/s: 358501 rss: 42Mb L: 178/659 MS: 1 EraseBytes-
#33786525	REDUCE cov: 247 ft: 680 corp: 118/10984b lim: 4096 exec/s: 359431 rss: 42Mb L: 66/659 MS: 3 EraseBytes-ChangeBit-ChangeByte-
#34263692	REDUCE cov: 247 ft: 680 corp: 118/10983b lim: 4096 exec/s: 356913 rss: 42Mb L: 25/659 MS: 2 ChangeByte-EraseBytes-
#34475286	REDUCE cov: 247 ft: 680 corp: 118/10973b lim: 4096 exec/s: 359117 rss: 42Mb L: 193/659 MS: 4 ChangeByte-InsertByte-ChangeBinInt-CrossOver-
#34480937	REDUCE cov: 247 ft: 680 corp: 118/10963b lim: 4096 exec/s: 359176 rss: 42Mb L: 183/659 MS: 1 EraseBytes-
#34629760	REDUCE cov: 247 ft: 680 corp: 118/10961b lim: 4096 exec/s: 357007 rss: 42Mb L: 181/659 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#34732376	REDUCE cov: 247 ft: 680 corp: 118/10878b lim: 4096 exec/s: 358065 rss: 42Mb L: 95/659 MS: 1 EraseBytes-
#34860307	REDUCE cov: 247 ft: 680 corp: 118/10876b lim: 4096 exec/s: 359384 rss: 42Mb L: 179/659 MS: 1 EraseBytes-
#35001365	REDUCE cov: 247 ft: 680 corp: 118/10868b lim: 4096 exec/s: 357156 rss: 42Mb L: 22/659 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#37307577	REDUCE cov: 247 ft: 680 corp: 118/10864b lim: 4096 exec/s: 362209 rss: 42Mb L: 91/659 MS: 2 EraseBytes-CopyPart-
#37553269	REDUCE cov: 247 ft: 680 corp: 118/10863b lim: 4096 exec/s: 361089 rss: 42Mb L: 90/659 MS: 2 ChangeBinInt-EraseBytes-
#37808453	REDUCE cov: 247 ft: 680 corp: 118/10857b lim: 4096 exec/s: 360080 rss: 42Mb L: 26/659 MS: 4 ChangeBinInt-CrossOver-ShuffleBytes-EraseBytes-
#37838799	REDUCE cov: 247 ft: 680 corp: 118/10854b lim: 4096 exec/s: 360369 rss: 42Mb L: 466/659 MS: 1 EraseBytes-
#38251006	REDUCE cov: 247 ft: 680 corp: 118/10852b lim: 4096 exec/s: 360858 rss: 42Mb L: 64/659 MS: 2 ChangeBinInt-EraseBytes-
#38457167	REDUCE cov: 247 ft: 680 corp: 118/10851b lim: 4096 exec/s: 362803 rss: 42Mb L: 25/659 MS: 1 EraseBytes-
#38483613	REDUCE cov: 247 ft: 680 corp: 118/10843b lim: 4096 exec/s: 363052 rss: 42Mb L: 458/659 MS: 1 EraseBytes-
#38891279	REDUCE cov: 247 ft: 680 corp: 118/10842b lim: 4096 exec/s: 363469 rss: 42Mb L: 48/659 MS: 1 EraseBytes-
#39688895	REDUCE cov: 247 ft: 680 corp: 118/10841b lim: 4096 exec/s: 360808 rss: 42Mb L: 89/659 MS: 1 EraseBytes-
#39733488	REDUCE cov: 247 ft: 680 corp: 118/10839b lim: 4096 exec/s: 361213 rss: 42Mb L: 31/659 MS: 3 CMP-CopyPart-EraseBytes- DE: "\003www\006google\003\000om\000\000\001\000\001"-
#43576147	REDUCE cov: 247 ft: 680 corp: 118/10837b lim: 4096 exec/s: 366186 rss: 42Mb L: 51/659 MS: 4 ChangeByte-ChangeASCIIInt-EraseBytes-CopyPart-
#43996897	DONE   cov: 247 ft: 680 corp: 118/10837b lim: 4096 exec/s: 363610 rss: 42Mb
###### Recommended dictionary. ######
"\003\000" # Uses: 90245
"\001\000\000\000" # Uses: 90626
"\001\000\000\000\000\000\000\023" # Uses: 90500
"\000\000" # Uses: 90920
"\377\377\377\377" # Uses: 90346
"\377\377\377\377\377\377\377\377" # Uses: 90959
"\003www\006google\003com\000\000\001\000\001" # Uses: 89787
"\000\000\000\000\000\000\000\000" # Uses: 90868
"\000\000\000\000\000\000\000\011" # Uses: 90733
"\000\000\000\366" # Uses: 90418
"\003\000T\000\000\201\200\000\001" # Uses: 90414
"s\000\000\000\000\000\000\000" # Uses: 89693
"\000/" # Uses: 90687
"\004\000\000\000" # Uses: 90192
"\000\000\000\000\000\000\000D" # Uses: 90384
"\010\000\000\000\000\000\000\000" # Uses: 90294
"u\000" # Uses: 89791
"\003w|w\006google\003com\000\000\001\000\001" # Uses: 88305
"\025\000" # Uses: 90021
"\000\000\000\000" # Uses: 89811
"\216\377\377\377" # Uses: 89115
"\377\377\377\377\377\377\377!" # Uses: 90086
"\003www\006googl\005\005\005\005\005\005\005\005\004name\004test\000\000\034\000\001" # Uses: 86388
"\000\000\000\000\000\000\000:" # Uses: 89293
"\003www\006googu\000\003com\000\000\001\000\001" # Uses: 88057
"\377\377\377\361" # Uses: 86993
"\377\377\377N" # Uses: 85813
"\376\377\377\372" # Uses: 86502
"\006\000\000\000" # Uses: 85594
"\001\023" # Uses: 84138
"\377\377\377\377\377\377\3773" # Uses: 84728
"\000\017" # Uses: 83738
"\003www\006gookl\005\005\005e\005c\005\003\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005%om\000\000\001\000\001" # Uses: 76601
"\000v" # Uses: 83962
"\000=" # Uses: 82931
"\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005le\003com\000\000\001\000\001" # Uses: 77525
"\001\000\000\000\000\000\000\012" # Uses: 80484
"\001\000\000\000\000\000\000\000" # Uses: 78486
"\001\000\000\000\000\000\000\013" # Uses: 76126
"\003www\006go\177gje\004\000\004\004\004\004\004\004\012\004\004\004\004\004\271\004\004\004\004\004\003com\000\000\001\000\001" # Uses: 67135
"\377\342" # Uses: 72039
"\211\000\000\000\000\000\000\000" # Uses: 70739
"3\000\000\000" # Uses: 61709
"\000\000\000\001" # Uses: 60174
"O\000" # Uses: 59611
"\376\377\377\377" # Uses: 52695
"\002\000" # Uses: 51686
"\347\001\000\000\000\000\000\000" # Uses: 44347
"\002\000\000\000\000\000\000\000" # Uses: 37915
"\005\000\000\000\000\000\000\000" # Uses: 31994
"\003www\006google\003\000om\000\000\001\000\001" # Uses: 7375
###### End of recommended dictionary. ######
Done 43996897 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.PfvjdjwmHV corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.onIJzJZ0pc corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#6296484	REDUCE cov: 101 ft: 280 corp: 67/1254b lim: 4096 exec/s: 1574121 rss: 42Mb L: 22/132 MS: 4 CrossOver-CrossOver-ShuffleBytes-EraseBytes-
#6406499	REDUCE cov: 101 ft: 280 corp: 67/1242b lim: 4096 exec/s: 1601624 rss: 42Mb L: 3/132 MS: 5 ChangeByte-EraseBytes-EraseBytes-EraseBytes-EraseBytes-
#6421620	REDUCE cov: 101 ft: 280 corp: 67/1241b lim: 4096 exec/s: 1605405 rss: 42Mb L: 2/132 MS: 1 EraseBytes-
#7323468	REDUCE cov: 101 ft: 280 corp: 67/1234b lim: 4096 exec/s: 1464693 rss: 42Mb L: 11/132 MS: 3 CopyPart-EraseBytes-ChangeByte-
#8125431	REDUCE cov: 101 ft: 280 corp: 67/1232b lim: 4096 exec/s: 1625086 rss: 42Mb L: 20/132 MS: 3 EraseBytes-ChangeBinInt-CopyPart-
#8137248	REDUCE cov: 101 ft: 280 corp: 67/1229b lim: 4096 exec/s: 1627449 rss: 42Mb L: 17/132 MS: 2 CrossOver-EraseBytes-
#8210219	REDUCE cov: 101 ft: 280 corp: 67/1228b lim: 4096 exec/s: 1642043 rss: 42Mb L: 16/132 MS: 1 EraseBytes-
#8388608	pulse  cov: 101 ft: 280 corp: 67/1228b lim: 4096 exec/s: 1398101 rss: 42Mb
#8741841	REDUCE cov: 101 ft: 280 corp: 67/1227b lim: 4096 exec/s: 1456973 rss: 42Mb L: 10/132 MS: 2 EraseBytes-ChangeBit-
#9140105	REDUCE cov: 101 ft: 280 corp: 67/1226b lim: 4096 exec/s: 1523350 rss: 42Mb L: 21/132 MS: 4 ChangeBinInt-ChangeBinInt-InsertByte-EraseBytes-
#12092075	REDUCE cov: 101 ft: 280 corp: 67/1223b lim: 4096 exec/s: 1511509 rss: 42Mb L: 12/132 MS: 5 ChangeByte-ChangeByte-PersAutoDict-EraseBytes-CrossOver- DE: "\005\000\000\000\000\000\000\000"-
#12108928	REDUCE cov: 101 ft: 280 corp: 67/1222b lim: 4096 exec/s: 1513616 rss: 42Mb L: 11/132 MS: 3 CopyPart-ChangeByte-EraseBytes-
#12109914	REDUCE cov: 101 ft: 280 corp: 67/1221b lim: 4096 exec/s: 1513739 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#12555257	REDUCE cov: 101 ft: 280 corp: 67/1211b lim: 4096 exec/s: 1395028 rss: 42Mb L: 5/132 MS: 3 EraseBytes-ChangeBit-EraseBytes-
#13629565	REDUCE cov: 101 ft: 284 corp: 68/1341b lim: 4096 exec/s: 1514396 rss: 42Mb L: 130/132 MS: 3 ChangeBit-CopyPart-CopyPart-
#13630001	NEW    cov: 101 ft: 288 corp: 69/1458b lim: 4096 exec/s: 1514444 rss: 42Mb L: 117/132 MS: 1 EraseBytes-
#14101067	REDUCE cov: 101 ft: 288 corp: 69/1451b lim: 4096 exec/s: 1410106 rss: 42Mb L: 123/132 MS: 1 EraseBytes-
#14146505	REDUCE cov: 101 ft: 288 corp: 69/1447b lim: 4096 exec/s: 1414650 rss: 42Mb L: 113/132 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#14278786	REDUCE cov: 101 ft: 288 corp: 69/1446b lim: 4096 exec/s: 1427878 rss: 42Mb L: 112/132 MS: 1 EraseBytes-
#14366342	REDUCE cov: 101 ft: 288 corp: 69/1444b lim: 4096 exec/s: 1436634 rss: 42Mb L: 121/132 MS: 1 EraseBytes-
#14716023	REDUCE cov: 101 ft: 288 corp: 69/1441b lim: 4096 exec/s: 1471602 rss: 42Mb L: 118/132 MS: 1 EraseBytes-
#15211559	REDUCE cov: 101 ft: 288 corp: 69/1439b lim: 4096 exec/s: 1382869 rss: 42Mb L: 116/132 MS: 1 EraseBytes-
#15284447	REDUCE cov: 101 ft: 288 corp: 69/1438b lim: 4096 exec/s: 1389495 rss: 42Mb L: 9/132 MS: 3 CMP-EraseBytes-ChangeBinInt- DE: "\000\000\000\000"-
#15584399	REDUCE cov: 101 ft: 309 corp: 70/1549b lim: 4096 exec/s: 1416763 rss: 42Mb L: 111/132 MS: 2 CMP-EraseBytes- DE: "\000\006"-
#15985542	REDUCE cov: 101 ft: 309 corp: 70/1547b lim: 4096 exec/s: 1453231 rss: 42Mb L: 114/132 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "\000\006"-
#16097653	REDUCE cov: 101 ft: 309 corp: 70/1546b lim: 4096 exec/s: 1463423 rss: 42Mb L: 113/132 MS: 1 EraseBytes-
#16117879	REDUCE cov: 101 ft: 309 corp: 70/1545b lim: 4096 exec/s: 1465261 rss: 42Mb L: 112/132 MS: 1 EraseBytes-
#16247594	REDUCE cov: 101 ft: 309 corp: 70/1544b lim: 4096 exec/s: 1477054 rss: 42Mb L: 111/132 MS: 5 PersAutoDict-CopyPart-ShuffleBytes-ChangeBinInt-EraseBytes- DE: "\000\006"-
#16597285	REDUCE cov: 101 ft: 309 corp: 70/1543b lim: 4096 exec/s: 1383107 rss: 42Mb L: 111/132 MS: 1 EraseBytes-
#16665293	REDUCE cov: 101 ft: 309 corp: 70/1540b lim: 4096 exec/s: 1388774 rss: 42Mb L: 19/132 MS: 3 PersAutoDict-EraseBytes-ChangeBinInt- DE: "\005\000\000\000\000\000\000\000"-
#16777216	pulse  cov: 101 ft: 309 corp: 70/1540b lim: 4096 exec/s: 1398101 rss: 42Mb
#18873802	REDUCE cov: 101 ft: 309 corp: 70/1538b lim: 4096 exec/s: 1451830 rss: 42Mb L: 8/132 MS: 4 EraseBytes-EraseBytes-CrossOver-ShuffleBytes-
#20999208	REDUCE cov: 101 ft: 309 corp: 70/1537b lim: 4096 exec/s: 1399947 rss: 42Mb L: 47/132 MS: 1 EraseBytes-
#22077547	REDUCE cov: 101 ft: 309 corp: 70/1526b lim: 4096 exec/s: 1471836 rss: 42Mb L: 100/132 MS: 4 ShuffleBytes-CMP-EraseBytes-ChangeByte- DE: "\000\000\000\000\000\000\000\017"-
#22294518	REDUCE cov: 101 ft: 309 corp: 70/1522b lim: 4096 exec/s: 1393407 rss: 42Mb L: 96/132 MS: 1 EraseBytes-
#22367455	REDUCE cov: 101 ft: 309 corp: 70/1512b lim: 4096 exec/s: 1397965 rss: 42Mb L: 12/132 MS: 2 EraseBytes-ChangeBinInt-
#22726552	REDUCE cov: 101 ft: 309 corp: 70/1511b lim: 4096 exec/s: 1420409 rss: 42Mb L: 95/132 MS: 2 InsertByte-EraseBytes-
#23024534	REDUCE cov: 101 ft: 309 corp: 70/1506b lim: 4096 exec/s: 1439033 rss: 42Mb L: 7/132 MS: 2 CrossOver-EraseBytes-
#26072918	REDUCE cov: 101 ft: 309 corp: 70/1503b lim: 4096 exec/s: 1448495 rss: 42Mb L: 4/132 MS: 4 EraseBytes-ShuffleBytes-ChangeASCIIInt-ChangeBinInt-
#26596400	REDUCE cov: 101 ft: 309 corp: 70/1502b lim: 4096 exec/s: 1399810 rss: 42Mb L: 5/132 MS: 2 EraseBytes-ChangeBinInt-
#29217422	REDUCE cov: 101 ft: 309 corp: 70/1501b lim: 4096 exec/s: 1460871 rss: 42Mb L: 20/132 MS: 2 EraseBytes-ChangeBit-
#29288478	REDUCE cov: 101 ft: 309 corp: 70/1500b lim: 4096 exec/s: 1464423 rss: 42Mb L: 19/132 MS: 1 EraseBytes-
#33554432	pulse  cov: 101 ft: 309 corp: 70/1500b lim: 4096 exec/s: 1458888 rss: 42Mb
#41485531	REDUCE cov: 101 ft: 309 corp: 70/1492b lim: 4096 exec/s: 1430535 rss: 42Mb L: 14/132 MS: 3 CopyPart-ChangeBinInt-EraseBytes-
#42260925	REDUCE cov: 101 ft: 309 corp: 70/1491b lim: 4096 exec/s: 1457273 rss: 42Mb L: 4/132 MS: 4 CrossOver-ChangeByte-ChangeByte-EraseBytes-
#51010549	REDUCE cov: 101 ft: 309 corp: 70/1487b lim: 4096 exec/s: 1416959 rss: 42Mb L: 15/132 MS: 4 EraseBytes-PersAutoDict-ChangeBinInt-CrossOver- DE: "\000\000\000\000"-
#57651422	REDUCE cov: 101 ft: 309 corp: 70/1481b lim: 4096 exec/s: 1441285 rss: 42Mb L: 12/132 MS: 3 EraseBytes-ChangeBit-ShuffleBytes-
#60542155	REDUCE cov: 101 ft: 309 corp: 70/1475b lim: 4096 exec/s: 1441479 rss: 42Mb L: 17/132 MS: 3 CopyPart-EraseBytes-CrossOver-
#61246222	REDUCE cov: 101 ft: 309 corp: 70/1474b lim: 4096 exec/s: 1424330 rss: 42Mb L: 16/132 MS: 2 CopyPart-EraseBytes-
#65253400	REDUCE cov: 101 ft: 309 corp: 70/1468b lim: 4096 exec/s: 1450075 rss: 42Mb L: 8/132 MS: 3 EraseBytes-CrossOver-EraseBytes-
#66530918	REDUCE cov: 101 ft: 309 corp: 70/1467b lim: 4096 exec/s: 1446324 rss: 42Mb L: 18/132 MS: 3 EraseBytes-PersAutoDict-ChangeBit- DE: "\000\006"-
#67108864	pulse  cov: 101 ft: 309 corp: 70/1467b lim: 4096 exec/s: 1427848 rss: 42Mb
#70075140	REDUCE cov: 101 ft: 309 corp: 70/1465b lim: 4096 exec/s: 1430104 rss: 42Mb L: 45/132 MS: 2 ChangeBit-EraseBytes-
#70572086	REDUCE cov: 101 ft: 309 corp: 70/1464b lim: 4096 exec/s: 1440246 rss: 42Mb L: 44/132 MS: 1 EraseBytes-
#71517297	REDUCE cov: 101 ft: 309 corp: 70/1463b lim: 4096 exec/s: 1459536 rss: 42Mb L: 43/132 MS: 1 EraseBytes-
#80120739	REDUCE cov: 101 ft: 309 corp: 70/1462b lim: 4096 exec/s: 1456740 rss: 42Mb L: 4/132 MS: 2 ChangeBit-EraseBytes-
#111314237	REDUCE cov: 101 ft: 309 corp: 70/1461b lim: 4096 exec/s: 1464661 rss: 42Mb L: 10/132 MS: 3 CrossOver-CopyPart-EraseBytes-
#111325653	REDUCE cov: 101 ft: 309 corp: 70/1460b lim: 4096 exec/s: 1464811 rss: 42Mb L: 9/132 MS: 1 EraseBytes-
#113171525	REDUCE cov: 101 ft: 309 corp: 70/1459b lim: 4096 exec/s: 1450916 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#114715105	REDUCE cov: 101 ft: 309 corp: 70/1456b lim: 4096 exec/s: 1452089 rss: 42Mb L: 18/132 MS: 3 CrossOver-EraseBytes-CrossOver-
#114831216	REDUCE cov: 101 ft: 309 corp: 70/1454b lim: 4096 exec/s: 1453559 rss: 42Mb L: 16/132 MS: 1 EraseBytes-
#114883208	REDUCE cov: 101 ft: 309 corp: 70/1451b lim: 4096 exec/s: 1454217 rss: 42Mb L: 13/132 MS: 2 ChangeBit-EraseBytes-
#114989879	REDUCE cov: 101 ft: 309 corp: 70/1448b lim: 4096 exec/s: 1455568 rss: 42Mb L: 10/132 MS: 1 EraseBytes-
#117068360	REDUCE cov: 101 ft: 309 corp: 70/1447b lim: 4096 exec/s: 1463354 rss: 42Mb L: 9/132 MS: 1 EraseBytes-
#121392346	REDUCE cov: 101 ft: 309 corp: 70/1446b lim: 4096 exec/s: 1462558 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#134217728	pulse  cov: 101 ft: 309 corp: 70/1446b lim: 4096 exec/s: 1458888 rss: 42Mb
#176508401	DONE   cov: 101 ft: 309 corp: 70/1446b lim: 4096 exec/s: 1458747 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\000" # Uses: 1669986
"\005\000\000\000\000\000\000\000" # Uses: 1671233
"\035\000\000\300" # Uses: 1719178
"\001\000" # Uses: 1731448
"\017\000\000 " # Uses: 1719623
"?\000\000\025" # Uses: 1719766
"\013\000\000\000\000\000\000\000" # Uses: 1667037
"\000\000\000\000" # Uses: 1514022
"\000\006" # Uses: 1523226
"\000\000\000\000\000\000\000\017" # Uses: 1396703
###### End of recommended dictionary. ######
Done 176508401 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.onIJzJZ0pc corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.reessvrOgF corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\004\000\000\000\000\000\000\000" # Uses: 1166
"\000\000\000\000\000\000\000\006" # Uses: 1120
"]\000" # Uses: 1112
"\001\000\000\000\000\000\000<" # Uses: 1064
"\000\000\000\012" # Uses: 1089
"\216\001\000\000\000\000\000\000" # Uses: 1095
"\377\250" # Uses: 1107
"\311\001\000\000\000\000\000\000" # Uses: 1067
"\004\000" # Uses: 1099
"8\000\000\000\000\000\000\000" # Uses: 1100
"\000\000\000\010" # Uses: 1037
"R\000\000\000\000\000\000\000" # Uses: 1055
"\321\001\000\000\000\000\000\000" # Uses: 1014
"\007\000\000\000\000\000\000\000" # Uses: 970
"\000\000\000\000\000\000\000\004" # Uses: 1007
"<\000\000\000\000\000\000\000" # Uses: 964
"\377\377';" # Uses: 937
"\377\377\377\377" # Uses: 960
"K\000\000\000" # Uses: 980
"\001\000\376\377" # Uses: 937
"\027\000\000\000" # Uses: 902
";\000" # Uses: 967
"\007\000\000\000" # Uses: 972
"\017\377\377\377\377\377\377\377" # Uses: 930
"\001\000\000\000\000\000\000\030" # Uses: 898
"e\000\000\000\000\000\000\000" # Uses: 907
"\000\000\000\000\000\000\000\020" # Uses: 938
"UUUUUUU\005" # Uses: 885
"\376\376\376\377" # Uses: 873
"P\000\000\000" # Uses: 870
"\025\000" # Uses: 874
"\223$I\222$I\222\004" # Uses: 765
"\021\000\000\000\000\000\000\000" # Uses: 804
"\037\000\000\000\000\000\000\000" # Uses: 813
"\367\000\000\000" # Uses: 760
":\000\000\000" # Uses: 769
"\006\000\000\000\000\000\000\000" # Uses: 758
"\200\000\000\000\000\000\000\001" # Uses: 780
"\377\377\377\377\377\377\377," # Uses: 748
"Q\000\000\000" # Uses: 689
"\377\377\377\005" # Uses: 718
"\000\000\000\002" # Uses: 716
"!\000\000\000" # Uses: 702
"w\000\000\000\000\000\000\000" # Uses: 733
"\000\000\000\000\000\000\000R" # Uses: 712
"~\000" # Uses: 708
"\013\000\000\000" # Uses: 698
"\377\377\377S" # Uses: 622
"\000\366\377\377" # Uses: 685
"\031\000\000\000\000\000\000\000" # Uses: 570
"I\000\000\000" # Uses: 596
"\027\300\376\377" # Uses: 615
"R\372\000\024\000\000\000\000" # Uses: 539
"\027\000\000\000\000\000\000\000" # Uses: 558
"\014\000" # Uses: 564
"}\000\000\000" # Uses: 523
"\376\000\000\000" # Uses: 513
"\000M" # Uses: 525
"Q\000" # Uses: 471
"<\000" # Uses: 475
"\000\000\000\000\000\000\014\262" # Uses: 434
"\001\000\000\000\000\000\000\004" # Uses: 410
"\000o" # Uses: 395
"\000\000\000\000\000\000\000\017" # Uses: 325
"\376\000\342B" # Uses: 320
"\001\000\000\000\000\000\000\222" # Uses: 311
"\005UUUUUUU" # Uses: 303
"\0009" # Uses: 311
"\001\014" # Uses: 312
"B\000\000\000" # Uses: 300
"&\000\000\000\000\000\000\000" # Uses: 181
"\027\000" # Uses: 203
"\0019" # Uses: 127
"\377\377\377[" # Uses: 109
"\001\033" # Uses: 32
"\377\377\377\377\377\377\014\000" # Uses: 23
"\005\000" # Uses: 17
"!\000\000\000\000\000\000\000" # Uses: 6
###### End of recommended dictionary. ######
Done 1865417 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.reessvrOgF corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.LMg2b02iTo corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 121
```
"\006gate\000" # Uses: 299
"\006\006\006\006\006\377" # Uses: 277
"\013\013\013\013\365\354\013\013\013\013\013" # Uses: 306
"\013\013\013\013\013\013\013\013\013\004\013" # Uses: 276
"\377\377\377P" # Uses: 308
"\006\006\006\006\006\007" # Uses: 293
"\006\000\000\000\000\000\000\000" # Uses: 290
"#\000\000\000\000\000\000\000" # Uses: 290
"\001\000\000\000" # Uses: 267
"\377\377\377\377\377\377\377\013" # Uses: 261
"\006\006\006\006\006\004" # Uses: 287
"\020\000\000\000\000\000\000\000" # Uses: 296
"\011\000\000\000\000\000\000\000" # Uses: 269
"\022\000" # Uses: 257
"\016\000" # Uses: 249
"\001\000\000\000\000\000\000\030" # Uses: 271
"\377\003" # Uses: 228
"\006gat\013\013" # Uses: 229
"\377\014" # Uses: 247
"\254\013\013\013\013\013\020\000\013\013\013" # Uses: 259
"TUUUUUU\005" # Uses: 246
"\\\000\000\000" # Uses: 206
"fetch-mode\010navigate\005\007x=6\000y=2\016" # Uses: 191
">\000\000\000" # Uses: 235
"\033\000\000\000\000\000\000\000" # Uses: 192
"feTch-mo\000\001\000\000\000\000\000\000\000\000\000cNdd\000\000\000\000\260\260" # Uses: 192
"T\000\017www.exa$ple.com\003\005https\377\000\000\000\000\000\000\000\000\000\000\000\000\000\000\001\000-\000\000\000\000\000\000\000\000\000\000" # Uses: 192
"feTch-mo\000\001\000\000\000\000\000\000\000\000\000cNdd\000\000\000\000\000\000" # Uses: 195
" \377\377\377\377\377\377\377" # Uses: 205
"\375\005\006\006\006\006" # Uses: 187
"?\000" # Uses: 195
";\000" # Uses: 204
"\000\000\000\000\000\000\000=" # Uses: 190
"T\000\017www.exa$ple.com\003\005https\377\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000-fe\001\002\377\377\377\003\000\377\377" # Uses: 214
"\377\377\377\377" # Uses: 160
"\000\000\000\000\000\000\000\017" # Uses: 188
"~\000\000\000" # Uses: 200
"\377\377\377\377\377\377\377\001" # Uses: 165
"T\000\017www.example.com\003\005https\377\001\002\377\377\377\003\000\377\377\377\377\377\377\377\000\000\000\001\000-fe\001\002\377\377\377" # Uses: 197
"\000\000\000\000\000\000\000\224" # Uses: 171
"\377\255" # Uses: 183
"\224\322\302\377" # Uses: 171
">\000" # Uses: 154
"\005\000\000\000" # Uses: 160
"\006\006\006\002\006\006" # Uses: 152
"\001I" # Uses: 157
"0000000000000000000\355000000000000" # Uses: 130
"T\000w\017w.ewxample.com\003\005https\377\001\002\377\377\377\003\000\377\377\377\377\377\377\377\377\000\000\020\025\025\025\025\025\025\025\025\025" # Uses: 148
"\034\000\000\000" # Uses: 110
"\031\001\000\000\000\000\000\000" # Uses: 90
"\000-fetc" # Uses: 127
"\013\013\013\013\013\013\000\000\013\013\013" # Uses: 111
"\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\377\377\377\377\377\377\000\004\000e\000\000\000\000\000\000\000\000\000\000" # Uses: 101
"\000\000\000\000\000\000\000\035" # Uses: 108
"\006\000" # Uses: 126
"S\000\000\000" # Uses: 96
"fetch-\006\006\006\006\006\006\006\006\006\006\006\006\006\002\006\006\006\006\006\006\006\006\006" # Uses: 91
"\001\000\000\000\000\000\000V" # Uses: 105
"\006\006\006\006\007\006" # Uses: 97
"\377\377\377\377\377\377\377\005" # Uses: 86
"\013\013\013\013\013\365\354\013\013\006\000" # Uses: 105
"\000\002" # Uses: 93
"\377\377\016\301" # Uses: 90
"T\000\017ww\352.example.com\003\005 https\377\001\002\377\377\377\003\000\377\377\377\377\377\377\377\377\000\000\020\000\000\000\000\000\000\000\000" # Uses: 87
"\000\000\000\000" # Uses: 93
"\201\000\000\000" # Uses: 95
"S\000\000\000\000\000\000\000" # Uses: 61
"\006\006\006\006\006\022" # Uses: 61
"]\000" # Uses: 53
"fe\001\002\377\377\377\003\000\377\377\377\377\377\377\377\377\000\000\020\000\000\000\000\000\000\000\000\000" # Uses: 52
"\377\377\377\342" # Uses: 60
"\016\000\000\000\000\000\000\000" # Uses: 54
"\001\000\000\000\000\006\214\265" # Uses: 51
"\000\006\000\006\000\006" # Uses: 45
"J\000\000\000" # Uses: 36
"6\000\000\000" # Uses: 6
"\001\000\000\000\000\000\000U" # Uses: 6
"\377>" # Uses: 9
###### End of recommended dictionary. ######
Done 1686156 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.LMg2b02iTo corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.tk1oHqNBKF corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\363\376\377\000" # Uses: 1117
"T\000" # Uses: 1133
"\001\000\000h" # Uses: 1159
"\364\004\030\000" # Uses: 1189
"\001\000\000\000" # Uses: 1188
"\005\323" # Uses: 1105
"\033\000\000\000\000\000\000\000" # Uses: 1123
"`N" # Uses: 1139
"\271\007" # Uses: 1129
"\001\003" # Uses: 1129
"\377\377\377\377\377\377\377\000" # Uses: 1095
"\012\000\000\000" # Uses: 1135
"\000\210\206\375" # Uses: 1094
"\006UUUUUUU" # Uses: 1038
"\263\000\000\000" # Uses: 1055
"\266\377\011\000" # Uses: 1018
"\001\000\000\000\000\000\000\310" # Uses: 992
"\001\250\377\226" # Uses: 1019
"\001\000\000\000\000\000\000 " # Uses: 1112
"x\000\000\000\000\000\000\000" # Uses: 1086
"\017\000\000\000\000\000\000\000" # Uses: 999
"\001\000\000\000\000\000\000\034" # Uses: 965
"\034\000" # Uses: 926
"\263d" # Uses: 923
">\000\000\000\000\000\000\000" # Uses: 899
"\000\000\000\021" # Uses: 869
"\000\000\000\000\000\000\001\015" # Uses: 893
"\256\000\000\000\000\000\000\000" # Uses: 870
"?\000\000\000\000\000\000\000" # Uses: 839
"\305\377\377\000" # Uses: 887
"\001\000\377\377" # Uses: 835
"k\000\000\000" # Uses: 809
"\272\000\000\000\000\000\000\000" # Uses: 836
"\317\003\000\000\000\000\000\000" # Uses: 839
"\000\000\000\000\000\000\000\002" # Uses: 849
"\367\007\000\000\000\000\000\000" # Uses: 740
"\020\000\000\000\000\000\000\000" # Uses: 747
"\001\000\000\000\000\000\000\002" # Uses: 723
"\000\010" # Uses: 682
"m\002\000\000\000\000\000\000" # Uses: 669
"\377\377\377~" # Uses: 688
"\377\003\001\342" # Uses: 753
"\000\000\000\000\000\000\000\014" # Uses: 690
"\000\376\376\236" # Uses: 620
"\035\000\000\000" # Uses: 634
"\001\000\000\247" # Uses: 591
"\377\375\001\232" # Uses: 600
"\011\252\252\252\252\252\252\252" # Uses: 599
"\377\005" # Uses: 539
"\377\377\377\377" # Uses: 534
"\001\010" # Uses: 499
"\263\000\000\000\000\000\000\000" # Uses: 452
"\377\003\007\276" # Uses: 442
"\263\000\002\000" # Uses: 400
"\000\000\000\000\000\000\000\012" # Uses: 403
"\251\252\252\252\252\252\252\012" # Uses: 391
"(\375\000\000" # Uses: 361
"\000\000\000\177" # Uses: 387
"\000\001\007\376" # Uses: 348
"\377\377\001\323" # Uses: 309
"\004\000" # Uses: 258
")\373\001\000" # Uses: 265
"\025\000\000\000\000\000\000\000" # Uses: 197
"\201\006\000\000\000\000\000\000" # Uses: 210
"A\376a\000" # Uses: 182
"\027\376\377\000" # Uses: 164
"\366\003\006\000" # Uses: 152
"\001\000\000\000\000\000\000\007" # Uses: 143
"\001\000\000\000\000\000\030\000" # Uses: 147
"\377K\377j" # Uses: 141
"\217\004\005\000" # Uses: 106
"u\001\000\000" # Uses: 106
"\000\030\004\030" # Uses: 103
" \000\000\000\000\000\000\000" # Uses: 59
"\001\000\000\000\000\000\000\203" # Uses: 49
"\000\000\003\010" # Uses: 46
"'pp\000" # Uses: 20
"\376\377\007\000" # Uses: 17
###### End of recommended dictionary. ######
Done 1971960 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.tk1oHqNBKF corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.GHFInjtDJG corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000?" # Uses: 607
"\037\365" # Uses: 569
"\000\007" # Uses: 684
"UTH\000" # Uses: 612
"\035\032\000\000" # Uses: 590
"\011\252\252\252\252\252\252\252" # Uses: 600
"\005\000\000\000" # Uses: 590
"\377\377\377\377\377\377\377\207" # Uses: 546
"\377\377\377\377\377\377\377^" # Uses: 588
"\226&" # Uses: 611
"\232\007" # Uses: 664
"\010\000\000\000" # Uses: 567
"\231\000\000\000\000\000\000\000" # Uses: 591
"\001\000'\000" # Uses: 564
"\000\000\000\000\000\000\000\220" # Uses: 597
"\377\377\377\377\377\377\377\350" # Uses: 582
"\304\000\000\000\000\000\000\000" # Uses: 612
"n\000\000\000\000\000\000\000" # Uses: 603
"\001\000\000K" # Uses: 592
"\001\000\036\326" # Uses: 559
"\372-\000\000" # Uses: 573
"UnknownFramePayload 8" # Uses: 547
"\000\001" # Uses: 514
"\377\377\377\024" # Uses: 525
"\000\002" # Uses: 544
"\000\003" # Uses: 501
"(\001\000\000\000\000\000\000" # Uses: 481
"\000\000\000\000\000\000\000S" # Uses: 457
"\001\000\000\003" # Uses: 452
"\377\377\377\377\377\377\377\340" # Uses: 474
"\001\000\000\000\000\000\000\021" # Uses: 456
"#\000\000\000" # Uses: 409
"\252\252\252\252\252\252\252\012" # Uses: 435
"\253\252\252\252\252\252\252\012" # Uses: 406
"\377\377\377x" # Uses: 394
"%\000\000\000" # Uses: 356
"\251\252\252\252\252\252\252\012" # Uses: 329
"\205\000\000\000\000\000\000\000" # Uses: 373
"\261\015\000\000\000\000\000\000" # Uses: 363
"\021\363" # Uses: 353
"\214\000\000\000\000\000\000\000" # Uses: 317
"\000\000\000\000\000\000\000Q" # Uses: 320
"Q\000\000\000" # Uses: 330
"\031\364" # Uses: 338
"\000\000\000\000\000\000\001\000" # Uses: 349
"\001\000\000\002" # Uses: 320
"\001\000\000\000\000\000\000\037" # Uses: 339
"$\031" # Uses: 295
"\000\000\000\261" # Uses: 327
"\000\000\000K" # Uses: 316
"\026\370" # Uses: 290
"$\001\005\000" # Uses: 281
"\001\025" # Uses: 259
"\264\000\000\000\000\000\000\000" # Uses: 233
"\377\377\377\250" # Uses: 234
"\024\000" # Uses: 209
"\000M" # Uses: 218
"\000\000\000\000\000\000\001\264" # Uses: 207
"\000\000\000\000\000\000\001 " # Uses: 185
"\001\000\000\000\000\000\000\214" # Uses: 161
"\245\"" # Uses: 177
"UUUUUUU\005" # Uses: 160
"V\000\000\000\000\000\000\000" # Uses: 167
"\000\000\000\000\000\000\000e" # Uses: 157
"\344\000" # Uses: 128
"#\036" # Uses: 135
"2\001\000\000\000\000\000\000" # Uses: 148
"\000\000\000\000\000\000\004\032" # Uses: 97
"\000\000\000\000\000\000\001]" # Uses: 95
"\377\377" # Uses: 96
"\000." # Uses: 73
"\033\030" # Uses: 67
".\000\000\000\000\000\000\000" # Uses: 36
"\001\000\001\251" # Uses: 37
"\000\000\000\030" # Uses: 34
"c\000\000\000\000\000\000\000" # Uses: 30
"!\000\000\000\000\000\000\000" # Uses: 31
"\000\000\000\000\000\000\000," # Uses: 25
###### End of recommended dictionary. ######
Done 4353706 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.GHFInjtDJG corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.6SwQzJPAFp corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#19884208	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 202900 rss: 42Mb L: 363/3280 MS: 1 EraseBytes-
#19984747	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 203925 rss: 42Mb L: 1451/3280 MS: 4 EraseBytes-ChangeBit-ChangeByte-ChangeByte-
#19988429	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 203963 rss: 42Mb L: 228/3280 MS: 2 ChangeByte-EraseBytes-
#20232170	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 204365 rss: 42Mb L: 114/3280 MS: 1 EraseBytes-
#20394291	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 203942 rss: 42Mb L: 1445/3280 MS: 1 EraseBytes-
#20515182	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 203120 rss: 42Mb L: 208/3280 MS: 1 EraseBytes-
#20526896	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 203236 rss: 42Mb L: 16/3280 MS: 4 PersAutoDict-EraseBytes-CopyPart-ChangeBinInt- DE: "\001\005"-
#20851950	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 204430 rss: 42Mb L: 41/3280 MS: 4 CrossOver-ShuffleBytes-PersAutoDict-EraseBytes- DE: "\000\000"-
#20859439	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 204504 rss: 42Mb L: 111/3280 MS: 4 PersAutoDict-ChangeBinInt-ChangeBinInt-EraseBytes- DE: "\000\000\000\000\000\000\000 "-
#21090016	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 204757 rss: 42Mb L: 2294/3280 MS: 2 ChangeBinInt-EraseBytes-
#21121587	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205063 rss: 42Mb L: 68/3280 MS: 1 EraseBytes-
#21165875	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205493 rss: 42Mb L: 59/3280 MS: 3 ChangeASCIIInt-InsertByte-EraseBytes-
#21569827	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205426 rss: 42Mb L: 193/3280 MS: 2 InsertByte-EraseBytes-
#21576034	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205486 rss: 42Mb L: 11/3280 MS: 2 ChangeASCIIInt-EraseBytes-
#21937575	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205024 rss: 42Mb L: 36/3280 MS: 1 EraseBytes-
#22064282	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 206208 rss: 42Mb L: 40/3280 MS: 2 ChangeASCIIInt-EraseBytes-
#22195849	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205517 rss: 42Mb L: 20/3280 MS: 2 ChangeBit-EraseBytes-
#22607362	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205521 rss: 42Mb L: 13/3280 MS: 3 EraseBytes-ChangeBit-ChangeByte-
#22612193	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 205565 rss: 42Mb L: 86/3280 MS: 1 EraseBytes-
#22743309	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 206757 rss: 42Mb L: 329/3280 MS: 1 EraseBytes-
#23011460	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 207310 rss: 42Mb L: 209/3280 MS: 1 EraseBytes-
#23200168	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 207144 rss: 42Mb L: 11/3280 MS: 3 ChangeBinInt-ChangeASCIIInt-EraseBytes-
#23488244	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 207860 rss: 42Mb L: 35/3280 MS: 1 EraseBytes-
#23514980	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 208097 rss: 42Mb L: 83/3280 MS: 1 EraseBytes-
#23797511	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 206934 rss: 42Mb L: 915/3280 MS: 1 EraseBytes-
#23800175	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 206958 rss: 42Mb L: 362/3280 MS: 4 ShuffleBytes-ChangeBit-ShuffleBytes-EraseBytes-
#23909291	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 207906 rss: 42Mb L: 2278/3280 MS: 1 EraseBytes-
#24532938	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 207906 rss: 42Mb L: 82/3280 MS: 2 ChangeByte-EraseBytes-
#24557209	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 208111 rss: 42Mb L: 66/3280 MS: 1 EraseBytes-
#24780585	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 208240 rss: 42Mb L: 416/3280 MS: 1 EraseBytes-
#24904555	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 209281 rss: 42Mb L: 2276/3280 MS: 5 ChangeBit-CopyPart-CopyPart-ChangeBit-EraseBytes-
#24933393	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 207778 rss: 42Mb L: 404/3280 MS: 3 CrossOver-EraseBytes-CopyPart-
#24975089	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 208125 rss: 42Mb L: 374/3280 MS: 1 EraseBytes-
#25052166	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 208768 rss: 42Mb L: 390/3280 MS: 2 ChangeBinInt-EraseBytes-
#25122137	REDUCE cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 209351 rss: 42Mb L: 380/3280 MS: 1 EraseBytes-
#25168037	DONE   cov: 134 ft: 576 corp: 157/18Kb lim: 4096 exec/s: 208000 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 60267
"\000\000\000\000\000\000\000\027" # Uses: 56832
"\377\377\377\377\377\377\377\000" # Uses: 56549
"\377\377" # Uses: 60512
"\001\000" # Uses: 60676
"%\000\000\000\000\000\000\000" # Uses: 56320
"\005\000" # Uses: 59878
"\016\000\000\000" # Uses: 59746
"effffffD" # Uses: 56858
"\000\000\000\000\000\000\000 " # Uses: 56794
"\017\000\000\000" # Uses: 59444
"\001\000\000\000\000\000\000\000" # Uses: 56429
"\025\000" # Uses: 60233
"\001\005" # Uses: 59714
"\001\006" # Uses: 59904
"\377\010" # Uses: 59961
"\000\020" # Uses: 59677
"\001\000\000\000" # Uses: 59111
"\353\000" # Uses: 58911
"\377\377\377\377\377\377\377!" # Uses: 55957
"\006\000\000\000\000\000\000\000" # Uses: 55606
"\001\000\000\000\000\000\000\001" # Uses: 55417
"\377\377\377\377\377\377\377\377" # Uses: 55395
"\002\000\000\000\000\000\000\000" # Uses: 55090
"\015\000\000\000\000\000\000\000" # Uses: 54763
"\000\000\000\000" # Uses: 57382
"\377\377\377\021" # Uses: 57514
"\377\377\377\377\377\377\377\033" # Uses: 54236
"\377\034" # Uses: 57655
" \000\000\000\000\000\000\000" # Uses: 53888
"\011\000" # Uses: 57481
"\376\377\377\377\377\377\377\377" # Uses: 53775
"\001\000\000\006" # Uses: 52356
"\001\000\000\000\000\001I\362" # Uses: 49898
"\022\000\000\000\000\000\000\000" # Uses: 49371
"\023\000\000\000" # Uses: 52474
"\001\000\000\000\000\000\000\016" # Uses: 44818
"\001\000\000\012" # Uses: 41441
"\033\000" # Uses: 30426
"\000\001" # Uses: 22446
"\014\000\000\000" # Uses: 13665
###### End of recommended dictionary. ######
Done 25168037 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.6SwQzJPAFp corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.fRH6KS6K1l corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"con'eatcon" # Uses: 357
"\001\000\000\007" # Uses: 373
"\377\377\377\377\377\377\377\003" # Uses: 380
"t-cookie" # Uses: 333
"prote" # Uses: 358
"ic" # Uses: 366
"congt" # Uses: 319
"tr" # Uses: 315
"\002\227" # Uses: 348
"cot-nl" # Uses: 321
"\001\000\000\000\000\000\001\000" # Uses: 309
"\005UUUUUUU" # Uses: 345
"W\377\377\377" # Uses: 326
"\001\000\000\000\000\000\000\005" # Uses: 323
"\377\377\377\000" # Uses: 314
"cm+" # Uses: 340
"\000\000\000\010" # Uses: 334
"\377\377\377\003" # Uses: 289
"\377\377\377\307" # Uses: 296
"tran" # Uses: 279
"\215\236\003\263" # Uses: 304
"congth" # Uses: 273
"\024\000\000\000" # Uses: 300
"nica" # Uses: 287
"\001\000\000\000\000\000\000\010" # Uses: 288
"ce" # Uses: 328
"ie" # Uses: 273
"cat" # Uses: 270
"conite" # Uses: 251
"\221\377\377\377" # Uses: 252
"\024\007\037'" # Uses: 279
"con" # Uses: 219
"\377\377\377\377\377\377\377\016" # Uses: 257
"coe" # Uses: 250
"cu" # Uses: 212
"locai" # Uses: 222
"ct" # Uses: 249
"\371\377\377\377" # Uses: 191
"cki" # Uses: 237
"\020\000\000\000" # Uses: 240
"ncookie" # Uses: 215
"\000\021" # Uses: 189
"\377\377\377\215" # Uses: 219
"toent-ngt" # Uses: 231
"toent-" # Uses: 190
"nicatica" # Uses: 206
"1icot-oe" # Uses: 176
"ctransfer" # Uses: 177
"\000\012" # Uses: 186
"aiton" # Uses: 172
"\000\034" # Uses: 171
"coent-ng" # Uses: 160
"\377\377\377\377\377\377\377\005" # Uses: 139
"icae" # Uses: 150
"trizate" # Uses: 132
"ket-" # Uses: 139
"conientica" # Uses: 115
"mongt" # Uses: 107
"nt-ngth" # Uses: 110
"\000\000\000\202" # Uses: 116
"coen" # Uses: 103
"\253\252\252\252\252\252\252\012" # Uses: 99
"noent-n" # Uses: 113
",6\361\214" # Uses: 134
"\377\377\377\377\377\377\377\021" # Uses: 106
"dagi" # Uses: 108
"\001\000\000\004" # Uses: 110
"nicaticat" # Uses: 90
"\001\001" # Uses: 109
"hentic" # Uses: 78
"location" # Uses: 56
"icate" # Uses: 78
"ncoi&length" # Uses: 62
"coenn" # Uses: 51
"coent-" # Uses: 46
"czontent-v" # Uses: 28
"\377\377\377\372" # Uses: 29
"\004UUUUUUU" # Uses: 17
###### End of recommended dictionary. ######
Done 1655246 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.fRH6KS6K1l corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.J95PKrMEJh corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\321\225\005" # Uses: 1527
"\377\377\377\377t a\377\377\377t\337" # Uses: 1454
"3 2ten" # Uses: 1573
"\377\377\377\377\377\377\377." # Uses: 1432
":ookie" # Uses: 1530
"4\001\000\000" # Uses: 1505
"C 1Kn:" # Uses: 1462
"\003Z" # Uses: 1470
"\207\007\000\000\000\000\000\000" # Uses: 1334
"6aJN" # Uses: 1409
"\260\002\000\000\000\000\000\000" # Uses: 1399
"\003\377\377\377\377\377\377\377" # Uses: 1369
"\377\377\377\377\377\377\377\007" # Uses: 1393
"Cengro" # Uses: 1417
"http://ing:% chubnked" # Uses: 1385
"\032\000\000\000\000\000\000\000" # Uses: 1371
"http://inX/1.anoic:t" # Uses: 1293
",\001\000\000" # Uses: 1340
"-33o" # Uses: 1328
"=6777co" # Uses: 1325
"ht~tpar1.1 ati\357n:" # Uses: 1283
"llh" # Uses: 1328
"http" # Uses: 1272
"\377\377\377\377\377\377\3773" # Uses: 1287
"=677Aco" # Uses: 1225
"\001\000\000\310" # Uses: 1260
"httpation:" # Uses: 1216
"httationn:" # Uses: 1167
"\275\275i" # Uses: 1273
"http://ing:% chu\\nked" # Uses: 1130
"\377\377\377\377\377\377\377;" # Uses: 1151
"\377\377\377\377ed" # Uses: 1168
"\033\003\000\000\000\000\000\000" # Uses: 1107
"\377\014\355j" # Uses: 1079
"\002\000\000\000\000\000\000\000" # Uses: 1074
"\021'\000\000" # Uses: 1054
"-8~:" # Uses: 1027
"\001:" # Uses: 1090
":\234P\271" # Uses: 985
"\270\013\000\000" # Uses: 989
"httiotparf" # Uses: 1004
"HTT: \270\270" # Uses: 898
"]\021" # Uses: 949
"\001\213a\204" # Uses: 891
"\377\377\377" # Uses: 895
"\0024" # Uses: 839
"h he" # Uses: 784
"\016\000\000\000\000\000\000\000" # Uses: 857
"$ \366\374" # Uses: 811
"\216\305" # Uses: 804
"\377\377\377\377\377\377\377L" # Uses: 761
"httraa:\241\263ation:" # Uses: 703
"\002\000\000\000" # Uses: 660
"hhttion:" # Uses: 709
"5\001\000\000" # Uses: 657
"\377\377\377\377\377\377\3777" # Uses: 672
"http://foo?b/ra\225d|\302\344\366ved" # Uses: 694
"\001\000#\244" # Uses: 684
"0\011\011\011\011\011%" # Uses: 632
"\377\377\"\244" # Uses: 673
"\010!p\005" # Uses: 651
"\001\000\000\000\000\000\000\001" # Uses: 590
"\377\377\377\025" # Uses: 565
"\001\000\000\000\000\000\000\000" # Uses: 506
"$ \022\374" # Uses: 484
"H\303`6" # Uses: 457
"1 200 OK" # Uses: 472
"\001\000\000\000\000\000\000:" # Uses: 338
"\034http:\246/ing: ic:t" # Uses: 266
"-3\314o" # Uses: 220
"http?key=\366\366ved" # Uses: 167
"\377\377\377\377\374\377n:i,\001 a" # Uses: 132
"\003\275" # Uses: 79
"\377\377\277\377\377\377n:i,\001 a" # Uses: 90
"NS\2366" # Uses: 54
"\377\377\377\005" # Uses: 29
"\377\377\377\377\377\377n:i,\001 a" # Uses: 27
"TUUUUUU\005" # Uses: 0
###### End of recommended dictionary. ######
Done 3885673 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.J95PKrMEJh corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.qy3JeqryuA corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"gthO" # Uses: 987
"\322\355\035\266" # Uses: 1093
"\377\006" # Uses: 1030
"\031\000\000\000\000\000\000\000" # Uses: 1007
"0 OK" # Uses: 1051
"\312\000\000\000\000\000\000\000" # Uses: 999
"\310\334\331\266" # Uses: 1018
"\222\0254\324" # Uses: 952
"\010\005%ello" # Uses: 1024
"\000\000\000\000\000\000\000\200" # Uses: 938
"\010\005h]llo" # Uses: 952
"(\005hello" # Uses: 923
"\377\001" # Uses: 962
"\354\035\224\203" # Uses: 985
"2b" # Uses: 951
"\000\000\000\000\000\000\000\012" # Uses: 932
"2\230" # Uses: 991
"\022\2234\014" # Uses: 937
"\001\000\000\007" # Uses: 989
"\001\000\000\000\000\000@\000" # Uses: 880
"\216\376\377\377" # Uses: 929
"\0322" # Uses: 953
"\010\005hullo" # Uses: 949
"\377\005hello" # Uses: 865
"\000\000\000\005" # Uses: 935
"\223B\030." # Uses: 888
"\002\000\000\000" # Uses: 816
"\003\000\000\000" # Uses: 865
"\012\000\000\000" # Uses: 812
"1ent\323\263\232\227g h:1" # Uses: 783
"\010\000\000\000\000\000\000\000" # Uses: 730
"\220\013u>" # Uses: 733
"\377\377\376\216" # Uses: 734
"\001\000\000\000\000\000\000@" # Uses: 740
"\377\377\377\377\377\377\377=" # Uses: 743
"\317\364fu" # Uses: 713
"#2" # Uses: 700
"0K" # Uses: 645
"\377\005" # Uses: 702
"\010\005/\273B\256o" # Uses: 718
"\010\005hel!o" # Uses: 678
"\017\000\000\000\000\000\000\000" # Uses: 694
"\016\000\000\000" # Uses: 582
"\001\000\000\000\000\000\0004" # Uses: 542
"q\277\221\333" # Uses: 564
"\026\265\367\011" # Uses: 505
"(\332\007\033" # Uses: 504
";1" # Uses: 432
"-20" # Uses: 361
"\377\377\377\021" # Uses: 330
"P2" # Uses: 361
"an" # Uses: 331
"\010\005\221ello" # Uses: 331
"\377\377\377\377\377\377\377?" # Uses: 318
"e \022" # Uses: 309
"1ent-gehnL :1" # Uses: 318
"@1" # Uses: 299
"su\256%" # Uses: 309
"\377\377\377\377\377\377\377\026" # Uses: 290
"\272H\341\223" # Uses: 270
"\377\377\377\377\377\377\377\225" # Uses: 262
"001." # Uses: 225
"\022\354" # Uses: 210
"\235\377\377\377" # Uses: 221
"5\370\345\332" # Uses: 204
"' \010\005hello" # Uses: 222
"^Pi5" # Uses: 212
"\215\000\000\000\000\000\000\000" # Uses: 164
"\024\216\036\265" # Uses: 156
"\014) 396$" # Uses: 146
"\220\335\302N" # Uses: 141
"R\015C\014" # Uses: 131
"Hu\030\230" # Uses: 95
"p4\231\344" # Uses: 105
"\271\033\030\260" # Uses: 95
"W\224\002\266" # Uses: 72
"\010\005helld" # Uses: 51
"\216\012\342\261" # Uses: 28
###### End of recommended dictionary. ######
Done 2432282 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.qy3JeqryuA corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.tI507LiZ32 corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\013" # Uses: 50654
"\346\377\377\377" # Uses: 50701
"\360\377\377\377" # Uses: 50634
"\376\377\377\377" # Uses: 50560
"\"\000\000\000\000\000\000\000" # Uses: 50230
"\376\377\377\371" # Uses: 50281
"chromium.org" # Uses: 48160
"\377\377\377\306" # Uses: 50244
"\376\377\377\377\377\377\377\177" # Uses: 49803
"\004\000" # Uses: 49985
"chrnmium.org" # Uses: 48622
"\377\377\377\010" # Uses: 49617
"'\000" # Uses: 49535
"\025\000\000\000" # Uses: 49907
"chrom\001\000\000" # Uses: 49309
"\376\377\377\221" # Uses: 50016
"\377\377\377\221" # Uses: 49181
"hocr\000\001\000m" # Uses: 49219
"chromium.or_" # Uses: 48140
"\000\000\000\374" # Uses: 49421
"ch\001\000\000\000um.org" # Uses: 47715
"\376\377\377\346" # Uses: 49315
"\377\000\000\000\000\000\000\000" # Uses: 48992
"\377\377\377\377\377\377\377\377" # Uses: 49015
"\265\377\377\377" # Uses: 49357
"\373\377\377\377" # Uses: 49021
"\376\377\377\377\377\377\377\376" # Uses: 48718
"chxom\001\000\000" # Uses: 48314
"\007\000\000\000" # Uses: 48918
"crromium.org" # Uses: 47317
"\007\000" # Uses: 48820
"\001\000\000\000\000\000\000\001" # Uses: 48690
"\001\000\000\000\000\000\000\003" # Uses: 48232
"\376\377\377\217" # Uses: 48579
"\323\377\377\377" # Uses: 48377
"\001\000\000\000\000\000\000X" # Uses: 48119
"chrom\001\000\007" # Uses: 48140
"\000\000\000\375" # Uses: 48036
"\014\000\000\000\000\000\000\000" # Uses: 47806
"\020\000\000\000\000\000\000\000" # Uses: 47683
"\001\006" # Uses: 47904
"\003\000\000\000\000\000\000\000" # Uses: 47529
"\001\000\000\001" # Uses: 47228
"\011\000" # Uses: 47619
"\001c" # Uses: 47319
"\012\000\000\000\000\000\000\000" # Uses: 46975
"?\000\000\000\000\000\000\000" # Uses: 47070
"\000\006" # Uses: 47335
"\377\377\377H" # Uses: 47170
" \001H`H`\000\006\000\000\000\000\000\000\210\210" # Uses: 43930
"f\221\222" # Uses: 46828
"R\000\000\000" # Uses: 45756
" \377\267\237\277`\000\000\000\000\000\000\000\000\210\210" # Uses: 43246
"U\000\000\000" # Uses: 45654
" \001H`H`\376\377\377\221\000\000\000\000\210\210" # Uses: 43068
"\010\010\014o" # Uses: 45400
"\010\371\010\010" # Uses: 45108
"\001\000\000\000\000\003^\275" # Uses: 44227
"\001\000\000\000\000\000\000\005" # Uses: 43712
"\031\000" # Uses: 41256
"bar" # Uses: 40246
"\030\010\010\010" # Uses: 39982
"\007\000\000\000\000\000\000\000" # Uses: 36916
"K\000" # Uses: 36726
"\010\010\010\010" # Uses: 33508
"(\000" # Uses: 31565
"\377," # Uses: 31431
"ch\000\002\000\003um.org" # Uses: 19258
"\227\377\377\377" # Uses: 19475
"\000\000\000\000\000\000\000\003" # Uses: 18067
"0\000\000\000" # Uses: 14566
"\377\011" # Uses: 12626
"\010\010\010\000" # Uses: 9352
"\010\000\000\000\000\000\000\000" # Uses: 9539
"Lar" # Uses: 7990
"foo" # Uses: 3950
"fo2" # Uses: 877
"\000\000\000\000\000\000\000\006" # Uses: 924
###### End of recommended dictionary. ######
Done 55459854 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.tI507LiZ32 corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.bdiJ0LeuMO corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\030" # Uses: 1945
"\001\000\000\000\0022\033." # Uses: 1951
"\000\000\000\010" # Uses: 2125
"Meqer" # Uses: 2050
"Meqe" # Uses: 2115
"nu 337" # Uses: 1982
"\377\377\377\032" # Uses: 1919
"Ve" # Uses: 1997
"\000\000\000\000\000\000\0008" # Uses: 1725
"NotAf" # Uses: 1881
"Blocp" # Uses: 1831
"Sefte" # Uses: 1780
"BlockedSfter" # Uses: 1607
"0\000\000\000\000\000\000\000" # Uses: 1742
"ContLent" # Uses: 1738
"\000\000\000\000\0020\323}" # Uses: 1772
"\377\377\377\024" # Uses: 1886
"\000\000\000\000\000\000\000\013" # Uses: 1761
"\353\377\377\377" # Uses: 1820
"BlockedSPon" # Uses: 1706
"\001\013" # Uses: 1814
"BPKIsw" # Uses: 1805
"\377\377\377\012" # Uses: 1679
"Seque" # Uses: 1721
"\376\377\377\355" # Uses: 1563
"~\377\377\377\377\377\377\377" # Uses: 1580
"Me;" # Uses: 1723
"\001\000\000\000\000\000\000\002" # Uses: 1545
"Content%" # Uses: 1528
"\001\000\000\000\000\000\001f" # Uses: 1550
"Contentq" # Uses: 1481
"Meqequenc" # Uses: 1362
"H\000\000\000\000\000\000\000" # Uses: 1508
"Blo" # Uses: 1450
"\000\000\000\376" # Uses: 1429
"\377\377\377\377\377\377\004M" # Uses: 1285
"\007\000\000\000\000\000\000\000" # Uses: 1300
"NotAfteronte" # Uses: 1247
"(Bl" # Uses: 1368
"\000\000\000\000\000\000\000^" # Uses: 1302
"BlockKs?on" # Uses: 1202
"NotType" # Uses: 1238
"SeKs?on" # Uses: 1244
"BlocpTypuence" # Uses: 1111
"BlockedSPKsotAfte" # Uses: 1080
"BlockedSPKstA" # Uses: 1094
"\000\000\000\000\000\000\000\327" # Uses: 1103
"ap" # Uses: 1216
"otNAf" # Uses: 1122
"BlockK" # Uses: 1197
"\377\377\377I" # Uses: 1146
"Seqeqer" # Uses: 1070
"%\277\341\027" # Uses: 1100
"Co" # Uses: 1166
",\004\000\000" # Uses: 1051
"\376\377\377\311" # Uses: 1038
"Conten" # Uses: 957
"\001\000\000\000\002(|t" # Uses: 881
"\020\000\000\000" # Uses: 936
"Sequecn" # Uses: 839
"er[" # Uses: 910
"\377\377\377\377\377\377\377\013" # Uses: 821
"appName" # Uses: 808
"\377\377\377\021" # Uses: 694
"5\001\000\000" # Uses: 702
"Seq" # Uses: 703
"\015\314\314\313" # Uses: 674
"\010\000" # Uses: 712
"\000\"" # Uses: 720
"6\000" # Uses: 566
"\011\000\000\000\000\000\000\000" # Uses: 485
"\001\000\000\000\000\000\000B" # Uses: 410
"B,ock" # Uses: 320
"\346\377\377\377" # Uses: 277
"S[[eq" # Uses: 256
"Blocpe" # Uses: 261
"Blocqer" # Uses: 91
"\222\001\000\000" # Uses: 7
###### End of recommended dictionary. ######
Done 5796509 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.bdiJ0LeuMO corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.U6QZLHRcmP corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#2741590	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 74097 rss: 42Mb L: 98/1600 MS: 3 ChangeBinInt-ChangeBinInt-EraseBytes-
#2766669	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 74774 rss: 42Mb L: 97/1600 MS: 4 CopyPart-ChangeASCIIInt-ChangeByte-EraseBytes-
#2776252	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 73059 rss: 42Mb L: 96/1600 MS: 3 ChangeByte-EraseBytes-InsertRepeatedBytes-
#3680051	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70770 rss: 42Mb L: 846/1600 MS: 4 PersAutoDict-InsertRepeatedBytes-ChangeBit-CrossOver- DE: "\004\000\000\000\000\000\000\000"-
#3682373	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70814 rss: 42Mb L: 748/1600 MS: 2 CrossOver-EraseBytes-
#3682845	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70823 rss: 42Mb L: 500/1600 MS: 2 CrossOver-EraseBytes-
#3685009	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70865 rss: 42Mb L: 319/1600 MS: 4 InsertRepeatedBytes-ChangeBit-EraseBytes-EraseBytes-
#3686930	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70902 rss: 42Mb L: 219/1600 MS: 1 EraseBytes-
#3687726	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70917 rss: 42Mb L: 166/1600 MS: 1 EraseBytes-
#3691812	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70996 rss: 42Mb L: 164/1600 MS: 1 EraseBytes-
#3692113	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 71002 rss: 42Mb L: 132/1600 MS: 1 EraseBytes-
#3700242	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 71158 rss: 42Mb L: 112/1600 MS: 4 ChangeBit-CopyPart-CrossOver-EraseBytes-
#3704470	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 71239 rss: 42Mb L: 103/1600 MS: 3 ChangeBit-InsertRepeatedBytes-EraseBytes-
#3718642	REDUCE cov: 187 ft: 589 corp: 99/27Kb lim: 4096 exec/s: 70163 rss: 42Mb L: 96/1600 MS: 2 ShuffleBytes-EraseBytes-
#4091644	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 69349 rss: 42Mb L: 96/1600 MS: 2 CrossOver-CopyPart-
#4194304	pulse  cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 68759 rss: 42Mb
#4232862	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 69391 rss: 42Mb L: 158/1600 MS: 3 ChangeBit-CopyPart-EraseBytes-
#4245188	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 69593 rss: 42Mb L: 155/1600 MS: 1 EraseBytes-
#4246984	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 69622 rss: 42Mb L: 133/1600 MS: 1 EraseBytes-
#4251263	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 69692 rss: 42Mb L: 130/1600 MS: 4 CrossOver-EraseBytes-ShuffleBytes-PersAutoDict- DE: "\017\000\000\000\000\000\000\000"-
#4312752	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 69560 rss: 42Mb L: 195/1600 MS: 4 EraseBytes-CopyPart-ChangeASCIIInt-InsertRepeatedBytes-
#4327978	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 68698 rss: 42Mb L: 129/1600 MS: 1 EraseBytes-
#5179905	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 67271 rss: 42Mb L: 193/1600 MS: 2 ChangeASCIIInt-EraseBytes-
#5338920	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 66736 rss: 42Mb L: 127/1600 MS: 5 CMP-PersAutoDict-ShuffleBytes-PersAutoDict-EraseBytes- DE: "\377\377(\312%\3544\324"-"\252\252\252\252\252\252\252\012"-"\377\377\377\377\377\377\377\011"-
#5363973	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 67049 rss: 42Mb L: 106/1600 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: "\000\000\000\000\000\000\000\001"-
#5398079	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 66642 rss: 42Mb L: 104/1600 MS: 1 EraseBytes-
#5401231	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 66681 rss: 42Mb L: 97/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377\377\377\377\011"-
#5744769	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 66799 rss: 42Mb L: 96/1600 MS: 3 PersAutoDict-InsertRepeatedBytes-EraseBytes- DE: "\377\377\377\377\377\377\377\007"-
#6034368	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 66311 rss: 42Mb L: 269/1600 MS: 4 InsertByte-CrossOver-CrossOver-EraseBytes-
#6040150	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 66375 rss: 42Mb L: 267/1600 MS: 2 CopyPart-EraseBytes-
#6052629	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 65789 rss: 42Mb L: 261/1600 MS: 4 ChangeBit-CopyPart-InsertByte-EraseBytes-
#6121819	REDUCE cov: 187 ft: 590 corp: 100/27Kb lim: 4096 exec/s: 65826 rss: 42Mb L: 257/1600 MS: 5 ChangeBit-ShuffleBytes-ShuffleBytes-InsertRepeatedBytes-EraseBytes-
#6161779	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 66255 rss: 42Mb L: 110/1600 MS: 5 ChangeASCIIInt-PersAutoDict-ChangeBinInt-InsertRepeatedBytes-InsertByte- DE: "\000\000\002\000"-
#6213103	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 66096 rss: 42Mb L: 256/1600 MS: 4 ShuffleBytes-ChangeASCIIInt-ChangeBit-EraseBytes-
#6361364	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 65581 rss: 42Mb L: 100/1600 MS: 1 EraseBytes-
#6806016	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 65442 rss: 42Mb L: 98/1600 MS: 2 EraseBytes-PersAutoDict- DE: "\004\000\000\000\000\000\000\000"-
#6866211	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 65392 rss: 42Mb L: 97/1600 MS: 5 CopyPart-InsertByte-CrossOver-ChangeBinInt-EraseBytes-
#7446993	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 64756 rss: 42Mb L: 190/1600 MS: 2 ChangeBinInt-EraseBytes-
#7449489	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 64219 rss: 42Mb L: 176/1600 MS: 1 EraseBytes-
#7458372	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 64296 rss: 42Mb L: 167/1600 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#7467863	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 64378 rss: 42Mb L: 163/1600 MS: 1 EraseBytes-
#7630499	NEW    cov: 187 ft: 594 corp: 102/28Kb lim: 4096 exec/s: 64121 rss: 42Mb L: 1263/1600 MS: 1 InsertRepeatedBytes-
#7636762	REDUCE cov: 187 ft: 594 corp: 102/28Kb lim: 4096 exec/s: 64174 rss: 42Mb L: 1160/1600 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\003"-
#7651305	REDUCE cov: 187 ft: 594 corp: 102/28Kb lim: 4096 exec/s: 64296 rss: 42Mb L: 96/1600 MS: 3 ShuffleBytes-EraseBytes-InsertByte-
#7657347	REDUCE cov: 187 ft: 594 corp: 102/27Kb lim: 4096 exec/s: 64347 rss: 42Mb L: 790/1600 MS: 2 CrossOver-EraseBytes-
#7740017	DONE   cov: 187 ft: 594 corp: 102/27Kb lim: 4096 exec/s: 63967 rss: 42Mb
###### Recommended dictionary. ######
"?\001\000\000\000\000\000\000" # Uses: 23757
"\252\252\252\252\252\252\252\012" # Uses: 23600
"\001\000\000\000\000\000\000\003" # Uses: 23492
"\216\000\000\000\000\000\000\000" # Uses: 23653
"\377\377\377\377\377\377\377\011" # Uses: 23724
"\001\000\000\003" # Uses: 23493
"d\001\000\000\000\000\000\000" # Uses: 23615
"\377\377" # Uses: 23712
"\000\000\000\000" # Uses: 23616
"\001\000\000\000\000\000\000\010" # Uses: 23446
"\000\000" # Uses: 23481
"\001\000\000\000" # Uses: 23580
"\377\377\377\377\377\377\377\377" # Uses: 23661
"\000\000\000\000\000\000\000\001" # Uses: 23610
"\004\000\000\000\000\000\000\000" # Uses: 23276
"\377\377\377\007" # Uses: 23606
"\377\377\377\377\377\377\377\027" # Uses: 23510
"\017\000\000\000\000\000\000\000" # Uses: 23076
"\376\377\377\357" # Uses: 22829
"\331\000\000\000\000\000\000\000" # Uses: 23325
"\001\000" # Uses: 23385
"htuA" # Uses: 23268
"\000\000\000\000\000\000\000M" # Uses: 23520
"ituA" # Uses: 23472
"\021\000" # Uses: 23500
"\010\000\000\000\000\000\000\000" # Uses: 23507
"\000\000\002\000" # Uses: 22643
"\377\377\377\377" # Uses: 20721
"\006\000\000\000\000\000\000\000" # Uses: 16991
"\377\377\377\377\377\377\377\007" # Uses: 14783
"\377\377(\312%\3544\324" # Uses: 6929
###### End of recommended dictionary. ######
Done 7740017 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.U6QZLHRcmP corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.eKNaJhUR8e corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 122
```
#7018008	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68804 rss: 42Mb L: 553/3224 MS: 2 CopyPart-EraseBytes-
#7019824	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68821 rss: 42Mb L: 997/3224 MS: 1 EraseBytes-
#7080267	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68740 rss: 42Mb L: 259/3224 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#7101123	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68942 rss: 42Mb L: 1949/3224 MS: 1 EraseBytes-
#7127749	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68536 rss: 42Mb L: 199/3224 MS: 1 EraseBytes-
#7176107	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 69001 rss: 42Mb L: 544/3224 MS: 3 ChangeBinInt-ChangeBinInt-EraseBytes-
#7191094	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68486 rss: 42Mb L: 251/3224 MS: 2 CrossOver-EraseBytes-
#7239396	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68946 rss: 42Mb L: 1920/3224 MS: 2 InsertByte-EraseBytes-
#7246147	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 69010 rss: 42Mb L: 154/3224 MS: 1 EraseBytes-
#7314845	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 69007 rss: 42Mb L: 1021/3224 MS: 3 EraseBytes-ChangeBinInt-CopyPart-
#7353819	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68727 rss: 42Mb L: 121/3224 MS: 4 InsertByte-ChangeByte-InsertByte-EraseBytes-
#7423773	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68738 rss: 42Mb L: 684/3224 MS: 4 InsertByte-ChangeASCIIInt-CopyPart-EraseBytes-
#7466860	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68503 rss: 42Mb L: 939/3224 MS: 2 ChangeBit-EraseBytes-
#7476961	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68595 rss: 42Mb L: 118/3224 MS: 1 EraseBytes-
#7487757	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68695 rss: 42Mb L: 347/3224 MS: 1 EraseBytes-
#7489559	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68711 rss: 42Mb L: 131/3224 MS: 2 ShuffleBytes-EraseBytes-
#7490521	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68720 rss: 42Mb L: 917/3224 MS: 2 ChangeBit-EraseBytes-
#7566743	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68788 rss: 42Mb L: 279/3224 MS: 2 ShuffleBytes-EraseBytes-
#7594053	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68414 rss: 42Mb L: 394/3224 MS: 5 ChangeBinInt-InsertByte-CrossOver-ChangeBit-EraseBytes-
#7670920	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68490 rss: 42Mb L: 168/3224 MS: 2 InsertByte-EraseBytes-
#7676448	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68539 rss: 42Mb L: 129/3224 MS: 3 ChangeByte-EraseBytes-InsertByte-
#7693220	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68689 rss: 42Mb L: 114/3224 MS: 2 InsertByte-EraseBytes-
#7780196	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68851 rss: 42Mb L: 105/3224 MS: 1 EraseBytes-
#7838313	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68757 rss: 42Mb L: 127/3224 MS: 2 PersAutoDict-EraseBytes- DE: "\177\000"-
#7892636	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68631 rss: 42Mb L: 1858/3224 MS: 3 CopyPart-CrossOver-EraseBytes-
#7947675	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68514 rss: 42Mb L: 902/3224 MS: 4 CopyPart-EraseBytes-ShuffleBytes-ChangeBinInt-
#8000931	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68973 rss: 42Mb L: 68/3224 MS: 1 EraseBytes-
#8004193	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68411 rss: 42Mb L: 278/3224 MS: 2 PersAutoDict-EraseBytes- DE: "\271\002\000\000\000\000\000\000"-
#8194186	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68858 rss: 42Mb L: 888/3224 MS: 3 ChangeBit-InsertByte-EraseBytes-
#8206377	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68961 rss: 42Mb L: 1844/3224 MS: 1 EraseBytes-
#8218339	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68486 rss: 42Mb L: 799/3224 MS: 2 CopyPart-EraseBytes-
#8250516	REDUCE cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68754 rss: 42Mb L: 797/3224 MS: 2 ShuffleBytes-EraseBytes-
#8276576	DONE   cov: 435 ft: 694 corp: 135/20Kb lim: 4096 exec/s: 68401 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\000" # Uses: 21286
"\015\000\000\000\000\000\000\000" # Uses: 21315
"~\377\377\377\377\377\377\377" # Uses: 21170
"\377\377\377\011" # Uses: 22341
"\377\377\377\377\377\377\377\030" # Uses: 21251
"193.0.0.0.12.2080768" # Uses: 18032
"1\0250\023\006" # Uses: 22108
"\201\000" # Uses: 23116
"\000\000\000\364" # Uses: 22300
"\014:9223372036854775680.562949953421185.2048229.24.343597383" # Uses: 14898
"1402\006\012+\006\001\004\001\202\332K/\001\014$1125899906842505.1" # Uses: 15848
"\000\000\000\000\000\000\000\325" # Uses: 21180
">\000" # Uses: 22864
"3.126.16049.2096002.0.16558.46.46.46.46.46.46.46.46.46.46.46.100" # Uses: 14458
"\325\000\000\000" # Uses: 21999
"\004\000\000\000\000\000\000\000" # Uses: 21051
"/\001\014U115.115.0.0.0.0.0.0.5120.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0" # Uses: 14307
"1\201\2530\201\250\006\012+\006\001\004\001\202\332K/\001\014\201\2312.255.16264.9222809086901348033.65.25.26843" # Uses: 14303
"\005\003\000\000\000\000\000\000" # Uses: 20402
"\001\000\000\000\000\000\000\004" # Uses: 19888
"\013\000\000\000" # Uses: 21173
"128.0.0.0.0.0.14720.0.0.1.1.129.1.1" # Uses: 15202
"\177\000" # Uses: 21437
"\004\000" # Uses: 21444
"\011\000\000\000" # Uses: 20489
"\001\000\000\000" # Uses: 20076
"\326\000" # Uses: 20278
"\251\252\252\252\252\252\252\002" # Uses: 18765
"\377\177" # Uses: 20024
"\377\377\377\177" # Uses: 19380
"\020\000\000 " # Uses: 15646
"\271\002\000\000\000\000\000\000" # Uses: 13344
"47.1.12.85.49.49.53.46.49.49.53.46.46.48.46.48.46.48.46.48.46.48" # Uses: 9483
"\013\000" # Uses: 12870
"\374\014\000\000\000\000\000\000" # Uses: 9642
"\351\005\000\000\000\000\000\000" # Uses: 5891
"\377\377\377\377\377\377\014\021" # Uses: 5176
"14375.2194.63" # Uses: 3834
"\377\377\377\206" # Uses: 4247
"72057594037927809.104.0.0.65.72057594037927840.72057594037927873" # Uses: 2508
"\001\000" # Uses: 3315
"\377\377\377\377" # Uses: 3187
"\000\000" # Uses: 3083
"\001\014\0041" # Uses: 2644
###### End of recommended dictionary. ######
Done 8276576 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.eKNaJhUR8e corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.Qn4nA2YTTa corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 121
```
"\012\000\000\000\000\000\000\000" # Uses: 42411
"\021\000\000 " # Uses: 42130
"u?" # Uses: 42138
"\017\000\000 " # Uses: 42320
"\033\000\000\000\000\000\000\000" # Uses: 41655
"US" # Uses: 42234
"0*\241(0&eeee" # Uses: 41811
"\007\000" # Uses: 42330
"\006\000" # Uses: 41858
"\236\000" # Uses: 41831
"\024\000\000@" # Uses: 42026
"@\000\000\012" # Uses: 41619
"om0oo" # Uses: 41366
"\011\000\000\000" # Uses: 41433
"U\010C" # Uses: 41329
"\001\000\000\000\000\000\000\025" # Uses: 41214
"\377\377\377\377\377\377\377\003" # Uses: 40868
"gax.Mpoo" # Uses: 40927
"\020\000\000\000\000\000\000\000" # Uses: 40950
"\015\000\000\240" # Uses: 40959
"\001\000\000\000\000\000\000\002" # Uses: 40535
"cali\307\011\006xam" # Uses: 40075
"\200\000" # Uses: 40948
"\002\000\000\000\000\000\000\000" # Uses: 40149
"\037\000\000\012" # Uses: 40172
"\377\015" # Uses: 40385
"gax.mpoo" # Uses: 39474
"\000\000\000\000\000\000\000\026" # Uses: 39650
"\000\000" # Uses: 39409
"\000\031" # Uses: 39134
"\375\377\000\000" # Uses: 38634
"\001\000\000\000\000\000\000\037" # Uses: 38699
"\000\000\000\000\000\000\001L" # Uses: 38617
"gax.tpoo" # Uses: 38389
"?\000\000\006" # Uses: 38712
"\001\000\000\000\000\000\000v" # Uses: 38008
"\357\274\212" # Uses: 38319
"\001\017" # Uses: 37780
"\007\000\000\000\000\000\000\000" # Uses: 37935
"\377\377" # Uses: 37310
" \000\000\020" # Uses: 36975
"\023\000" # Uses: 36252
"U\004\007" # Uses: 36538
"\000\013" # Uses: 35929
"\000\000\000\000\000\000\000(" # Uses: 35624
"!\000\000\021" # Uses: 35290
"#\000\000\000\000\000\000\000" # Uses: 35588
"\347\210\200\000\000\0000" # Uses: 35218
"\376\377\377\377\377\377\377\377" # Uses: 35075
"\037\000\000\021" # Uses: 34863
"u\023" # Uses: 34994
"\304\200" # Uses: 34764
"cafir\001\000\000\000\"" # Uses: 32688
"\377\377\377\377\377\377\377\024" # Uses: 31196
"\200\001\000\000\000\000\000\000" # Uses: 30176
"\375\320" # Uses: 30256
"\011\000\000@" # Uses: 29947
"\001UUUUUUU" # Uses: 29630
"\001\000\335\254" # Uses: 29401
"jp" # Uses: 28979
"\010\377\377\377\377\377\377\377" # Uses: 28533
"j\000\000\000\000\000\000\000" # Uses: 27903
"\021\000\000\000" # Uses: 24007
"!\000\000\030" # Uses: 24049
"\235\001" # Uses: 23886
"\000\000\000\020" # Uses: 23768
"\035\000\000\000\000\000\000\000" # Uses: 23539
"gax.mpOo" # Uses: 22889
"\200\000\000\010" # Uses: 21230
"gax.mp*o" # Uses: 14565
"\367\377\377\377\377\377\377\177" # Uses: 14404
"\377\376" # Uses: 13386
"\201\000\000\000" # Uses: 13015
"*\257\037\340" # Uses: 10211
"\006\000\000\000\000\000\000\000" # Uses: 7410
"\022\000\000\000\000\000\000\000" # Uses: 6901
"\000\000\000\012" # Uses: 1191
"Y\004\006" # Uses: 542
###### End of recommended dictionary. ######
Done 56084300 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.Qn4nA2YTTa corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.JPcAUFLgXG corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#45203594	NEW    cov: 755 ft: 1970 corp: 721/107Kb lim: 4580 exec/s: 486060 rss: 42Mb L: 446/2080 MS: 4 ShuffleBytes-CopyPart-ChangeASCIIInt-CopyPart-
#45283090	REDUCE cov: 755 ft: 1970 corp: 721/107Kb lim: 4580 exec/s: 486914 rss: 42Mb L: 428/2080 MS: 1 EraseBytes-
#45419260	NEW    cov: 755 ft: 1971 corp: 722/108Kb lim: 4580 exec/s: 488379 rss: 42Mb L: 446/2080 MS: 5 CMP-ChangeByte-ChangeBinInt-CrossOver-CrossOver- DE: "\000\000\000\000\000\000\000\261"-
#45591688	REDUCE cov: 755 ft: 1971 corp: 722/108Kb lim: 4580 exec/s: 485017 rss: 42Mb L: 161/2080 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#46046039	REDUCE cov: 755 ft: 1971 corp: 722/108Kb lim: 4580 exec/s: 484695 rss: 42Mb L: 227/2080 MS: 1 EraseBytes-
#46206599	NEW    cov: 755 ft: 1972 corp: 723/108Kb lim: 4580 exec/s: 481318 rss: 42Mb L: 256/2080 MS: 5 CopyPart-CopyPart-PersAutoDict-ChangeBit-CopyPart- DE: "\351\000\000\000\000\000\000\000"-
#46211340	NEW    cov: 755 ft: 1973 corp: 724/108Kb lim: 4580 exec/s: 481368 rss: 42Mb L: 256/2080 MS: 1 CrossOver-
#46293224	REDUCE cov: 755 ft: 1973 corp: 724/108Kb lim: 4580 exec/s: 482221 rss: 42Mb L: 83/2080 MS: 4 ShuffleBytes-EraseBytes-ShuffleBytes-ChangeBinInt-
#47299622	NEW    cov: 755 ft: 1974 corp: 725/109Kb lim: 4580 exec/s: 477773 rss: 42Mb L: 446/2080 MS: 3 CrossOver-CrossOver-CopyPart-
#47307469	NEW    cov: 755 ft: 1975 corp: 726/109Kb lim: 4580 exec/s: 477853 rss: 42Mb L: 446/2080 MS: 2 ChangeBit-ChangeBit-
#47974035	NEW    cov: 755 ft: 1976 corp: 727/109Kb lim: 4580 exec/s: 474990 rss: 42Mb L: 154/2080 MS: 1 CopyPart-
#48571753	REDUCE cov: 755 ft: 1976 corp: 727/109Kb lim: 4580 exec/s: 471570 rss: 42Mb L: 56/2080 MS: 3 EraseBytes-ShuffleBytes-PersAutoDict- DE: "!\000\000\000\000\000\000\000"-
#48801403	REDUCE cov: 755 ft: 1976 corp: 727/109Kb lim: 4580 exec/s: 469244 rss: 42Mb L: 256/2080 MS: 5 EraseBytes-ChangeBinInt-PersAutoDict-CopyPart-EraseBytes- DE: "\351\000\000\000\000\000\000\000"-
#49874519	NEW    cov: 755 ft: 1977 corp: 728/109Kb lim: 4580 exec/s: 466117 rss: 42Mb L: 87/2080 MS: 1 ChangeBinInt-
#50008977	REDUCE cov: 755 ft: 1977 corp: 728/109Kb lim: 4580 exec/s: 463046 rss: 42Mb L: 71/2080 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#50027510	REDUCE cov: 755 ft: 1977 corp: 728/109Kb lim: 4580 exec/s: 463217 rss: 42Mb L: 114/2080 MS: 3 EraseBytes-PersAutoDict-PersAutoDict- DE: "\027\001\000\000\000\000\000\000"-"[\000\000\000\000\000\000\000"-
#50099632	REDUCE cov: 755 ft: 1977 corp: 728/109Kb lim: 4580 exec/s: 463885 rss: 42Mb L: 112/2080 MS: 2 ChangeBit-EraseBytes-
#50476689	REDUCE cov: 755 ft: 1978 corp: 729/110Kb lim: 4580 exec/s: 463088 rss: 42Mb L: 444/2080 MS: 2 CrossOver-CrossOver-
#51132911	NEW    cov: 755 ft: 1979 corp: 730/110Kb lim: 4580 exec/s: 460656 rss: 42Mb L: 446/2080 MS: 2 CrossOver-CrossOver-
#51819280	NEW    cov: 755 ft: 1980 corp: 731/110Kb lim: 4580 exec/s: 454555 rss: 42Mb L: 446/2080 MS: 4 ChangeBit-ChangeByte-CrossOver-CopyPart-
#52087643	REDUCE cov: 755 ft: 1980 corp: 731/110Kb lim: 4580 exec/s: 456909 rss: 42Mb L: 159/2080 MS: 3 CopyPart-EraseBytes-ChangeBit-
#52166126	REDUCE cov: 755 ft: 1980 corp: 731/110Kb lim: 4580 exec/s: 453618 rss: 42Mb L: 146/2080 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#52226043	NEW    cov: 755 ft: 1981 corp: 732/111Kb lim: 4580 exec/s: 454139 rss: 42Mb L: 256/2080 MS: 2 ShuffleBytes-CopyPart-
#52596164	NEW    cov: 755 ft: 1982 corp: 733/111Kb lim: 4580 exec/s: 453415 rss: 42Mb L: 446/2080 MS: 1 CopyPart-
#53893080	REDUCE cov: 755 ft: 1982 corp: 733/111Kb lim: 4580 exec/s: 449109 rss: 42Mb L: 139/2080 MS: 1 EraseBytes-
#54088735	DONE   cov: 755 ft: 1982 corp: 733/111Kb lim: 4580 exec/s: 447014 rss: 42Mb
###### Recommended dictionary. ######
"\002\000\000\000\000\000\000\000" # Uses: 152335
"\004\000\000\000\000\000\000\000" # Uses: 142272
"\000\000\000\000\000\000\000\000" # Uses: 141555
"ONCA" # Uses: 141410
"\022CN-" # Uses: 141388
"\016\000\000\000\000\000\000\000" # Uses: 140361
"\377\377\377\377\377\377\377\377" # Uses: 141506
"\207ACN" # Uses: 141704
"PNCD" # Uses: 140872
".NC\023" # Uses: 140726
"\000\000\000\000\007\033\312}" # Uses: 140178
"\000\000\000\000\000\000\000\037" # Uses: 139601
"HC\000\000" # Uses: 139282
"\211w\032\007\000\000\000\000" # Uses: 137500
"\001\000\000\000\000\000\000\000" # Uses: 136469
"\376\377\377\377\377\377\377\377" # Uses: 135833
"\377NC4" # Uses: 135387
"\013\000\000\000\000\000\000\000" # Uses: 133006
"I\000\000\000\000\000\000\000" # Uses: 132945
"\024\000\000\000\000\000\000\000" # Uses: 124848
"\377\377\377\376" # Uses: 122693
"\000\000\000\000\000\000\000\010" # Uses: 112190
"[\000\000\000\000\000\000\000" # Uses: 112314
"\377\377\377\377\377\377\377\005" # Uses: 110610
"QNCF" # Uses: 109768
"PNCA" # Uses: 106671
"\377\377\377\377\377\377\377N" # Uses: 98948
"!\000\000\000\000\000\000\000" # Uses: 98421
"\001\000\000\000\000\000\000." # Uses: 95087
"#\000\000\000\000\000\000\000" # Uses: 94195
"QNCA" # Uses: 94085
"\307\000\000\000\000\000\000\000" # Uses: 89307
"NNC," # Uses: 89335
"\027\001\000\000\000\000\000\000" # Uses: 87965
"\001\000\000\000\000\000\0004" # Uses: 87185
"\021\000AP" # Uses: 83502
"x\000\000\000\000\000\000\000" # Uses: 71352
"-\000\000\000\000\000\000\000" # Uses: 67800
"\247\001\000\000\000\000\000\000" # Uses: 64480
"<\002\000\000\000\000\000\000" # Uses: 62814
"o\000\000\000\000\000\000\000" # Uses: 56786
"\001\000\000\000\000\000\000n" # Uses: 55271
"\377\377\377\377\377\377\001<" # Uses: 51277
"=\002\000\000" # Uses: 43443
"\001\000\000\000\000\000\000l" # Uses: 42107
"<:! " # Uses: 25289
"P\003\000\000\000\000\000\000" # Uses: 25328
"\351\000\000\000\000\000\000\000" # Uses: 23731
"\014\000\000\000\000\000\000\000" # Uses: 21783
"\001\000\000\000\000\000\0006" # Uses: 21106
"\000\000\000\000\000\000\000\261" # Uses: 15801
###### End of recommended dictionary. ######
Done 54088735 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.JPcAUFLgXG corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.La5iqRew0O corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\013" # Uses: 4481
"\001\000\000\000\000\000\000\006" # Uses: 4521
"\377\377\377\377\377\377\377\232" # Uses: 4442
"\000\000\000\000\000\000\000\200" # Uses: 4496
"\001\000\000\000\000\000\000\014" # Uses: 4383
"?\000\000\000\000\000\000\000" # Uses: 4472
"\377\377\377\377\377\377\377\000" # Uses: 4376
"\016\000\000\000\000\000\000\000" # Uses: 4374
"\377\377\377\377\377\377\377?" # Uses: 4344
"\222\000\000\000\000\000\000\000" # Uses: 4373
"\002\377\377\377\377\377\377\377" # Uses: 4344
"\007\000\000\000\000\000\000\000" # Uses: 4516
"\026\000\000\000\000\000\000\000" # Uses: 4348
"\000\000\000\000\000\000\000\001" # Uses: 4371
"\001\000\000\000\000\000\002d" # Uses: 4172
"P\000\000\000\000\000\000\000" # Uses: 4219
"\001\000\000\000\000\000\000\005" # Uses: 4184
"\025\000\000\000\000\000\000\000" # Uses: 4210
"\377\377\377\377\377\377\377\003" # Uses: 4192
"\001\000\000\000\000\000\006/" # Uses: 4150
"\377\377\377\377\377\377\377\002" # Uses: 4139
"\004\000" # Uses: 4130
"\001\000\000\000\000\000\000\200" # Uses: 4031
"\001\000\000\000\000\000\000\004" # Uses: 3958
"\377\377\377\377\377\377\3773" # Uses: 4060
"\377\377\377\377\377\377\377\016" # Uses: 3810
"\000\010\000\000\000\000\000\000" # Uses: 3923
"\254\252\252\252\252\252\252*" # Uses: 3889
"\370\377\377\377\377\377\377\177" # Uses: 3831
"\377\377\377\377\377\377\377\034" # Uses: 3670
"R\000\000\000\000\000\000\000" # Uses: 3761
"\377\377\377\377\377\377\377\226" # Uses: 3776
"\001\000\000\000\000\000\000\015" # Uses: 3666
"\033\000\000\000\000\000\000\000" # Uses: 3741
"\037\000\000\000\000\000\000\000" # Uses: 3685
"\230\000\000\000\000\000\000\000" # Uses: 3602
"\001\000\000\000\000\000\000\003" # Uses: 3692
"\001\000\000\000\000\000\000\236" # Uses: 3652
"}\000\000\000\000\000\000\000" # Uses: 3560
"\000\000\000\000\000\000\000\022" # Uses: 3577
"\377\377\377\377\377\377\3771" # Uses: 3580
"\376\377\377\377\377\377\377\377" # Uses: 3607
"\001\000\000\000\000\000\000\025" # Uses: 3509
"\377\377\377\377\377\377\377L" # Uses: 3438
"\377\001\000\000\000\000\000\000" # Uses: 3223
"\000\000\000\000\000\000\000 " # Uses: 3321
"\001\000\000\000\000\000\0000" # Uses: 3326
"\377\377\377\377\377\377\377\015" # Uses: 3271
"\001\000\000\000\000\000\000Q" # Uses: 3257
"\377\000\000\000\000\000\000\000" # Uses: 3211
"\001\000\000\000\000\000\000B" # Uses: 3219
"_\000\000\000\000\000\000\000" # Uses: 3048
"\200\000\000\000\000\000\000\000" # Uses: 2958
"\201\000\000\000\000\000\000\000" # Uses: 2902
"TUUUUUUU" # Uses: 2894
"\377\377\377\377\377\377\3776" # Uses: 2673
"\265\005\000\000\000\000\000\000" # Uses: 2732
"\000\000\000\000\000\000\000\003" # Uses: 2487
"\001\000\000\000\000\000\000\032" # Uses: 2351
"\001\000\000\000\000\000\000\024" # Uses: 2139
"\377\377\377\377\377\377\377\004" # Uses: 2108
"\000\000\000\000\000\000\000\023" # Uses: 2039
"\177\377\377\377\377\377\377\370" # Uses: 1915
"\000\003" # Uses: 1830
"\210\000\000\000\000\000\000\000" # Uses: 1641
"\001\000\000\000\000\013\237=" # Uses: 1602
"\001\000\000\000\000\000\000\002" # Uses: 1320
"\376\377\377\377\377\377\377\003" # Uses: 1291
"\027\000\000\000\000\000\000\000" # Uses: 1333
"b\000\000\000\000\000\000\000" # Uses: 1081
"\000\000\000\000\000\000\000\015" # Uses: 1085
"T\000\000\000\000\000\000\000" # Uses: 821
"\253\252\252\252\252\252\252*" # Uses: 772
"\023\000\000\000\000\000\000\000" # Uses: 774
"\001\000\000\000\000\000\000&" # Uses: 752
"\177\000\000\000\000\000\000\000" # Uses: 730
"x\000\000\000\000\000\000\000" # Uses: 234
"\000\000\000\000\000\000\002\000" # Uses: 201
###### End of recommended dictionary. ######
Done 10422946 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.La5iqRew0O corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.KmVJhHFqrI corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\334\002\000\000\000\000\000\000" # Uses: 3914
"\275\002" # Uses: 3855
"\377\377\001\275" # Uses: 3876
"\035\002\000\000\000\000\000\000" # Uses: 3833
"\001\000\000\000\000\000\007<" # Uses: 3714
"\031\000\000@" # Uses: 3782
"y\001\000\000\000\000\000\000" # Uses: 3773
"!\000\000\020" # Uses: 3668
"\377\377\000\255" # Uses: 3685
"\374\377\377\377\377\377\377\377" # Uses: 3655
" \000\000\020" # Uses: 3722
"\377\377\377\377\377\377\377\001" # Uses: 3640
"U\035$" # Uses: 3658
"\035\000" # Uses: 3638
"\000\007" # Uses: 3758
"\377\377\377\377\377\377\3779" # Uses: 3547
"\030\000" # Uses: 3508
"\377\377\377\377\377\377\001\252" # Uses: 3426
"\002\377\377\377\377\377\377\377" # Uses: 3531
"\247\014\000\000\000\000\000\000" # Uses: 3281
"\002\000\000\000\000\000\000\000" # Uses: 3551
"\000\000\000\000\000\000\004\245" # Uses: 3453
"\254\002\000\000" # Uses: 3433
"\000\000\000\000\000\000\010L" # Uses: 3463
"\001\017" # Uses: 3402
"U\004&" # Uses: 3326
"4\\\262.\035\214\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 3150
"\001\000\000\000\000\000\000\004" # Uses: 3009
"\240\013\000\000\000\000\000\000" # Uses: 3075
"U\300'\371\211\277\223\004T\203}=B\351#\306\356U\321o" # Uses: 3010
"\000\000\000\007" # Uses: 3054
"\003\000" # Uses: 2877
"\316$e\200p\273\304\270\301`\011\026\347\377d\335[\011\222_" # Uses: 2880
"\013\000\000\000" # Uses: 2825
"test intermediat\237\337\274\276" # Uses: 2876
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \254\033\2070\213b94\271\350\\\344-\315\037\"\355\001\271Y\224F\346\320\027\354\020H\231\251\273\022" # Uses: 2800
"\000\000\000\240" # Uses: 2750
"\232\001" # Uses: 2794
"\000\000\002\275" # Uses: 2751
"\006\000" # Uses: 2744
"\000\000\000\000\000\000\000\024" # Uses: 2767
"\000\000\000\004" # Uses: 2668
"\023\001\000\000\000\000\000\000" # Uses: 2702
"\000\000\000\000\000\011\304~" # Uses: 2549
"\000\000\000\000\000\000\000\016" # Uses: 2539
"\237\364y\350#\263\026\322\036\367\350J\352\331_\334x\001\227d" # Uses: 2481
"\010\000\000\000" # Uses: 2486
"\000\000\000\000\000\000\012\272" # Uses: 2337
"\000\000\000\000\000\000\000\006" # Uses: 2358
"\326\000" # Uses: 2282
"\352\377\377\377" # Uses: 2270
"\001\000\000\007" # Uses: 2138
"test intermediate\002ca" # Uses: 2153
"\200\000\000\000" # Uses: 2180
"\000\000\000\000\000\000\012x" # Uses: 2187
"3\007" # Uses: 2038
"\377\377" # Uses: 1871
"\011\001\000\000" # Uses: 1817
"\377\377\377\377\377\377\013\327" # Uses: 1714
"\000\000\000\000\000\000\007\355" # Uses: 1603
"\024\334\305v\230\205\202\002\214\001#\277\254d/\332\201y\003_" # Uses: 1582
"\000\000\000\000\000\000\010\034" # Uses: 1510
"4\\\262\201\035\214\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 1397
"\332\377\377\377" # Uses: 1327
"\021\000\000 " # Uses: 1175
"\377\377\377\005" # Uses: 1241
"\276\216w>\236\327\321\037D\177\334\267V#\202\224\363\316dr" # Uses: 1201
"$\007\000\000\000\000\000\000" # Uses: 1081
"\327\003\000\000\000\000\000\000" # Uses: 1071
"\025\000\000\000\000\000\000\000" # Uses: 1059
"\000\000\000\327" # Uses: 1015
"\360\377\377\377" # Uses: 963
"\007\000\000\000" # Uses: 426
"\000\000\000\006" # Uses: 274
"\371\377\377\377\377\377\377\177" # Uses: 216
"\001\000\000\000\000\000\000\036" # Uses: 221
"\004\253\202K\366F\261\036\262\331\260\022\361\363\223\263v)\374k" # Uses: 68
"\037\000\000\000\000\000\000\000" # Uses: 1
###### End of recommended dictionary. ######
Done 13566869 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.KmVJhHFqrI corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.xFGf1EE64K corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\3774F\327k" # Uses: 18725
"\377\377\377\377\377\377\377\003" # Uses: 18844
"\000\000\000\000\000\000\000\002" # Uses: 18753
"\000\000\000\000" # Uses: 19472
"\027\000\000\000" # Uses: 18995
"\200\001\000\000\000\000\000\000" # Uses: 18810
"\177\000\000\000\000\000\000\000" # Uses: 18786
"\376\377\377\373" # Uses: 19265
"@\000\000\031" # Uses: 19112
"\000\000\000\375" # Uses: 19338
"\020\000\000 " # Uses: 19168
"\001\000\000\200" # Uses: 19116
"\377\377" # Uses: 19304
"\000\030" # Uses: 19108
"\001\000\000\240" # Uses: 19238
"+\005\000\000" # Uses: 19077
"\377\377\377\013" # Uses: 19046
"D\000\000\000\000\000\000\000" # Uses: 18853
"-\035\017" # Uses: 19114
"\377\377\004Z" # Uses: 19151
"\007\000\000\000\000\000\000\000" # Uses: 18753
"\001\000\000\000\000\000\000T" # Uses: 18520
"\000\012" # Uses: 19124
"\001\000\000\000\000\000\000=" # Uses: 18591
"\007\000\000\000" # Uses: 19110
"*\206H\206\367\015\001\011" # Uses: 18589
"+\006\001\004\001\2027\025" # Uses: 18630
"+\006\001\005\015\007\001\001" # Uses: 18658
"\201\000\000\006" # Uses: 18827
"\237\000" # Uses: 18991
"\002\000\000\200" # Uses: 18947
"+\006\001" # Uses: 18912
"\000\000\000\000\000\000\002Y" # Uses: 18530
"\240\000\000\000" # Uses: 18537
"\001\000\000\000" # Uses: 18664
"\004\000\000\000" # Uses: 18425
"\177\377\377\377\377\377\377\377" # Uses: 18029
"\013\000\000\000" # Uses: 18125
"T\035\011" # Uses: 18111
"\315\001\000\000\000\000\000\000" # Uses: 17633
"\001\000\001\325" # Uses: 17860
"[\000\000\000\000\000\000\000" # Uses: 17496
"\201\377\037\340" # Uses: 17964
"\376\377\377\377\377\377\377\377" # Uses: 17391
"\001\000\000\000\000\000\000\004" # Uses: 17533
"+\006\001\004\001\2027\025\012" # Uses: 17594
"\377\377\377\002" # Uses: 17627
"\000\000\000\002" # Uses: 17409
"+\006\001\004\001\202\320\352" # Uses: 17463
"\377\377\377\237" # Uses: 17811
"\017\000\000 " # Uses: 17585
"\213:L5\000\000\000\000" # Uses: 16851
"\177\000\000\010" # Uses: 17151
"\001\000\005Z" # Uses: 16482
"\011\000\000\200" # Uses: 16715
"\010\000\000\200" # Uses: 16398
"\376\377\377\377\377\377\377\177" # Uses: 15921
"<?L5\000\000\000\000" # Uses: 15124
"@\000\000\003" # Uses: 15307
">\003\000\000" # Uses: 15287
"\000\000\000\000\000\000\000R" # Uses: 14947
"\201\000\000\000\000\000\000\000" # Uses: 14789
"\377\377\377\377\377\377\377\212" # Uses: 14357
"\000\000\000\0005J\037{" # Uses: 13775
"U\015%" # Uses: 13929
"\377\003" # Uses: 13862
"\001\000\000\000\000\000\000\222" # Uses: 13533
"\003\000\000\000" # Uses: 13569
"\373\377\377\377\377\377\377\377" # Uses: 13271
"\000\000\000\000\000\000\001\200" # Uses: 11489
"\001\001" # Uses: 11375
"\000\000\000\017" # Uses: 10419
"\002\000\000\000\000\000\000\000" # Uses: 9265
"\037\000\000\020" # Uses: 7878
"\177\000" # Uses: 6967
"\027\000" # Uses: 6224
"\377\377\377\374" # Uses: 5427
"\377\177" # Uses: 3478
###### End of recommended dictionary. ######
Done 29890850 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.xFGf1EE64K corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.E6nLbTF5GI corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\004" # Uses: 29615
"\200\000" # Uses: 30205
"\000\000\000\000" # Uses: 29896
"\377\377\377\377\377\377\377\377" # Uses: 29808
"\000\001\324\000" # Uses: 29949
" \000\000\020" # Uses: 29962
"\377\377\374\320" # Uses: 29907
"\000\000\000\000\000\000\000\004" # Uses: 29601
"\200\000\000\000" # Uses: 29538
"\377\377\377\377\377\377\377\021" # Uses: 29903
"\000\377" # Uses: 30376
"\001\000\000v" # Uses: 29707
"\177\000\000\000" # Uses: 29852
"\001\000\000\000\000\000\000\000" # Uses: 29697
"\377\377\377\013" # Uses: 30082
"\376\320" # Uses: 30036
"X\000\000\000" # Uses: 29592
"\260\001\000\000\000\000\000\000" # Uses: 29591
"\001\000\000\000\000\000\000\003" # Uses: 29886
"\000k" # Uses: 30209
"\000\000\000\000\000\000\000S" # Uses: 29635
"\004\000\000\000\000\000\000\000" # Uses: 29454
"\000\000\000k" # Uses: 29996
"\000\000\000\200" # Uses: 29733
"\021\000" # Uses: 30134
"\000\000\000\000\000\000\000\000" # Uses: 29628
"\011\000\000\000\000\000\000\000" # Uses: 30104
"\376\377\377\377" # Uses: 29875
"U%" # Uses: 29997
"\000\000\000\000\000\000\000\374" # Uses: 29777
"R\000\000\000" # Uses: 29793
"\177\000" # Uses: 29789
"(\001\000\000\000\000\000\000" # Uses: 29927
"\000\026" # Uses: 29896
"\001\000\000\000" # Uses: 29860
"\037\000\000\021" # Uses: 29925
"\321\375" # Uses: 30216
"\003\000\000\000\000\000\000\000" # Uses: 29491
"\001\000\000\000\000\000\000o" # Uses: 29475
"\000\000\000\000\000\000\000\031" # Uses: 29383
"9\000" # Uses: 29942
"\001\000\000\020" # Uses: 29400
"\001\000\375\320" # Uses: 29268
"\012\252\252\252\252\252\252\252" # Uses: 29491
"\007\000" # Uses: 29488
"\000\000\375\320" # Uses: 29397
"\002\000\000\000\000\000\000\000" # Uses: 29270
"\377\377\377\377\377\377\377\016" # Uses: 29204
"x\000\000\000\000\000\000\000" # Uses: 28567
"(\000\000\000" # Uses: 28800
"\377\377\377\177" # Uses: 28818
"\000\000\377\376" # Uses: 28497
"\376\377\377\377\377\377\377\377" # Uses: 27767
"\001\000\000\006" # Uses: 28034
"\024\000\000\000" # Uses: 27627
"\200\001\000\000\000\000\000\000" # Uses: 27439
"\001\200" # Uses: 27503
"\007\004\000\000" # Uses: 27285
"g\000\000\000" # Uses: 26976
"\377\377" # Uses: 26827
"\001\000\000b" # Uses: 26818
"\377\377\377b" # Uses: 25987
"\001\000\000\000\000\000\001v" # Uses: 25820
"\377\377\377\377\377\377\377\200" # Uses: 25556
"e\000" # Uses: 25674
"\377\377\377\377\377\377\3775" # Uses: 25233
"\000\000\000\000\000\000\000\\" # Uses: 24809
"\377\377\377\377\377\377\377\233" # Uses: 24266
"\377\377\377\003" # Uses: 24099
"\001\000\377\376" # Uses: 23928
"\010\000\000\000\000\000\000\000" # Uses: 22678
"p\000\000\000" # Uses: 22576
"*\001\000\000\000\000\000\000" # Uses: 22538
"\377\377\377\377\377\377\377+" # Uses: 12234
"A\000\000\000" # Uses: 12387
"\377\377\377B" # Uses: 12474
"\001\252" # Uses: 5722
"\000b" # Uses: 5191
###### End of recommended dictionary. ######
Done 24977011 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.E6nLbTF5GI corpus/parse_name`
```

