# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 25017e75850f506588ec53e9129d8312bc02aad0
run: https://github.com/NDevTK/APIClient/actions/runs/50930509549 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 16
```
  Downloaded tempfile v3.27.0
  Downloaded getrandom v0.4.2
  Downloaded serde_core v1.0.228
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded serde_derive v1.0.228
  Downloaded rayon-core v1.13.0
  Downloaded toml_parser v1.1.2+spec-1.1.0
  Downloaded bitflags v2.11.1
  Downloaded clap v4.6.1
  Downloaded indexmap v2.14.0
  Downloaded serde v1.0.228
  Downloaded memchr v2.8.0
  Downloaded clap_builder v4.6.0
  Downloaded serde_json v1.0.150
  Downloaded hashbrown v0.17.1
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
   Compiling utf8parse v0.2.2
   Compiling zmij v1.0.21
   Compiling syn v2.0.117
   Compiling crossbeam-epoch v0.9.18
   Compiling anstyle-parse v1.0.0
   Compiling anstyle v1.0.14
   Compiling rustix v1.1.4
   Compiling serde_json v1.0.150
   Compiling rayon-core v1.13.0
   Compiling camino v1.2.2
   Compiling getrandom v0.4.2
   Compiling anstyle-query v1.1.5
   Compiling thiserror v2.0.18
   Compiling colorchoice v1.0.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling serde v1.0.228
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling anyhow v1.0.102
   Compiling heck v0.5.0
   Compiling cfg-if v1.0.4
   Compiling itoa v1.0.18
   Compiling winnow v1.0.3
   Compiling linux-raw-sys v0.12.1
   Compiling memchr v2.8.0
   Compiling current_platform v0.2.0
   Compiling clap_lex v1.1.0
   Compiling strsim v0.11.1
   Compiling bitflags v2.11.1
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling clap_builder v4.6.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling cargo-platform v0.3.3
   Compiling either v1.16.0
   Compiling once_cell v1.21.4
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling rayon v1.12.0
   Compiling clap v4.6.1
   Compiling tempfile v3.27.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling cargo_metadata v0.23.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 14.96s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.xEVyyFOlb0 corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 192
```
"\031\000\000\000\000\000\000\000" # Uses: 325
"\000\000\000\000\000\000\000\030" # Uses: 310
"?\015\000\000\000\000\000\000" # Uses: 326
";\001" # Uses: 278
"\377\377\007\000" # Uses: 300
"\001\001\000\000" # Uses: 278
"\377\014" # Uses: 309
"\013\014\000\000\000\000\000\000" # Uses: 285
"\001\000\000\000\000\000\007C" # Uses: 302
"\001\000\016\263" # Uses: 279
"\000\000\000\000\000\000\006I" # Uses: 256
"\377\006\377\360" # Uses: 301
"\020\377\377\377\377\377\377\377" # Uses: 262
"\014\000\000\000" # Uses: 279
"\377\377\377\377\377\377\004n" # Uses: 253
"5\000\000\000\000\000\000\000" # Uses: 281
"\002\000\000\001" # Uses: 233
"\016\000" # Uses: 238
"\001\000\000\000\000\000\002x" # Uses: 260
"\000\000\000\000\000\000\0048" # Uses: 268
"\001\000\000\000\000\000\000<" # Uses: 268
"\377\377\377\222" # Uses: 218
"\001\000\000\000\000\000\000\014" # Uses: 268
"\001\000\000\005" # Uses: 251
"&\000\000\000\000\000\000\000" # Uses: 226
"\207\002\000\000\000\000\000\000" # Uses: 249
"\001\000\000x" # Uses: 255
"\001\000\000\000\000\000\000/" # Uses: 239
"\377\007" # Uses: 239
"\0000\000\000\000\000\000\000" # Uses: 249
"\006\000\000\000\000\000\000\000" # Uses: 228
"\036\002\000\000\000\000\000\000" # Uses: 227
"\000\000\000\000\000\000\001\200" # Uses: 206
"\377\377\005>" # Uses: 223
"\000\000\000\000\000\000\000\010" # Uses: 218
"\001\000\000\000\000\000\000\003" # Uses: 233
"\377\377\377\377\377\377\000\271" # Uses: 201
"\000\000\000\000\000\000\000\014" # Uses: 219
" \000\000\000\000\000\000\000" # Uses: 225
"9\002\000\000" # Uses: 209
"\007\000\000\000\000\000\000\000" # Uses: 195
"\242\002" # Uses: 174
"\017\377\377\377\377\377\377\377" # Uses: 189
"\000\000\000\024" # Uses: 180
"\001\000\010\000" # Uses: 174
"]\003" # Uses: 171
"\375F" # Uses: 178
"\033\000\000\000\000\000\000\000" # Uses: 185
"\001\000\000\000\000\000\000\001" # Uses: 125
"\001\000\000\022" # Uses: 143
"\377\002" # Uses: 108
";\025\000\000" # Uses: 105
"\000\000\000\000\000\000\000/" # Uses: 117
"\377\377\377\377\377\377\011M" # Uses: 121
"\012\000\000\000" # Uses: 92
"\361\002\000\000" # Uses: 77
"8\000" # Uses: 104
"\377\377\377\377\377\377\377\031" # Uses: 102
"\016\000\000\000" # Uses: 84
"\000\000\000\010" # Uses: 83
"\001@" # Uses: 78
"\377\377\377l" # Uses: 80
"8\004\000\000\000\000\000\000" # Uses: 64
"\026\000\000\000\000\000\000\000" # Uses: 83
"\006\000\000\000" # Uses: 76
"\001\000\000\000\000\000\002]" # Uses: 73
"\357\007\000\000" # Uses: 58
"y\002\000\000\000\000\000\000" # Uses: 60
"\030\025\000\000\000\000\000\000" # Uses: 35
"\377\003" # Uses: 44
"\001\000\000\000\000\000\000\005" # Uses: 33
"\030\000" # Uses: 25
"x\000\000\000\000\000\000\000" # Uses: 15
"E\377\377\000\000\000\000\000" # Uses: 23
"\000\007" # Uses: 15
"\377\001" # Uses: 11
"\251l" # Uses: 6
"\377\377\377\377\377\377\0016" # Uses: 2
###### End of recommended dictionary. ######
Done 1050599 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.xEVyyFOlb0 corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.ansDDIr2TA corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\007" # Uses: 2423
"\007\000\000\000\000\000\000\000" # Uses: 2364
"\377\377\377\372" # Uses: 2360
"\025\000\000@" # Uses: 2268
"\002\000\000\200" # Uses: 2323
"\377\014" # Uses: 2265
"\237\003\000\000\000\000\000\000" # Uses: 2279
"\201\000" # Uses: 2305
"\377\025" # Uses: 2260
"\017\000\000 " # Uses: 2236
"1\0170\015\006\003U\004\003\014\006target" # Uses: 2185
"\015\000\000\000\000\000\000\000" # Uses: 2264
"\020\000\000\000\000\000\000\000" # Uses: 2195
"\001\000\000\000\000\000\000W" # Uses: 2254
"z\000\000\000" # Uses: 2219
"\023\000" # Uses: 2138
"\245\003\000\000\000\000\000\000" # Uses: 2158
"\000\000\000\000\000\000\000\002" # Uses: 2028
"\030\000\000\000" # Uses: 1993
"\377\377\001\210" # Uses: 2032
"\000\000\000\000\000\000\000\006" # Uses: 1907
"\177\000\000\003" # Uses: 1910
"\000\000\000\376" # Uses: 1936
"\001\000\000\000\000\000\005\020" # Uses: 1839
"\377\005" # Uses: 1866
"\257\035\017" # Uses: 1772
"\017\000\000\000" # Uses: 1883
"\000\000\000\024" # Uses: 1790
"\001\000\000\020" # Uses: 1759
"\001\000\000\000\000\000\001\023" # Uses: 1806
"\377\377\377\373" # Uses: 1736
"\260\000\000\000\000\000\000\000" # Uses: 1669
"\000\000\000\012" # Uses: 1814
"$\000\000\000" # Uses: 1704
"\377\013" # Uses: 1716
"@\000\000\000\000\000\000\000" # Uses: 1652
"\000\000\000\373" # Uses: 1685
"U\035\024" # Uses: 1577
"\000\000\000\020" # Uses: 1587
"\001\000\000\230" # Uses: 1558
"\377\377\377\026" # Uses: 1532
"?\000\000\000\000\000\000\000" # Uses: 1524
"\026\000" # Uses: 1475
"\001\004" # Uses: 1376
"\000\000" # Uses: 1444
"\271\003\000\000\000\000\000\000" # Uses: 1309
"\377\377\377\377\377\377\377\001" # Uses: 1390
"\377\377\377\017" # Uses: 1329
"\376\320" # Uses: 1238
"\006\000\000\000\000\000\000\000" # Uses: 1245
"\254\036\000\000\000\000\000\000" # Uses: 1258
" \000\000\020" # Uses: 1160
"\025\000" # Uses: 1082
"0\015\006\011*\206H\206\367\015\001\001\005\005\000" # Uses: 1106
"\377\377\377\000" # Uses: 1109
"\177\377\377\377\377\377\377\371" # Uses: 1016
"\253\342\341" # Uses: 1085
"\001\000\000\027" # Uses: 1049
"\376\377\377\377\377\377\377\377" # Uses: 955
"1\0150\013\006\003U\004\003\014\004root" # Uses: 909
"1\0170\015\006\003\253\373\003\014\006\274arget" # Uses: 912
"\001\000\000\000\000\000\000\005" # Uses: 888
"\026\014\000\000\000\000\000\000" # Uses: 657
"\001\000\000\015" # Uses: 543
"\022\001\000\000\000\000\000\000" # Uses: 541
"\035U%" # Uses: 514
"0\015\006-*\206H\206\367\015\001\001\013\005\000" # Uses: 422
"\030\000\000\000\000\000\000\000" # Uses: 380
"\011\000\000\000\000\000\000\000" # Uses: 368
"\015\202\005\000\000\000\000\000" # Uses: 325
"\000\004" # Uses: 311
"\000\015" # Uses: 330
"W\035\017" # Uses: 257
"\001\000\375\320" # Uses: 191
"0\015\006\011*\206H\206\367\015\001\001\013\351\000" # Uses: 176
"\200\000\000\000" # Uses: 122
"\375\377\377\377" # Uses: 119
"\003\000\000\000" # Uses: 33
###### End of recommended dictionary. ######
Done 5843987 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.ansDDIr2TA corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.QUSFRaLBTV corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 121
```
#49666966	REDUCE cov: 448 ft: 844 corp: 222/8595b lim: 4096 exec/s: 871350 rss: 43Mb L: 9/133 MS: 4 EraseBytes-ChangeBinInt-ChangeByte-ChangeBinInt-
#50421982	REDUCE cov: 448 ft: 844 corp: 222/8594b lim: 4096 exec/s: 869344 rss: 43Mb L: 8/133 MS: 1 EraseBytes-
#56425020	REDUCE cov: 448 ft: 844 corp: 222/8589b lim: 4096 exec/s: 868077 rss: 43Mb L: 13/133 MS: 3 ChangeASCIIInt-EraseBytes-ChangeBit-
#56447907	REDUCE cov: 448 ft: 844 corp: 222/8586b lim: 4096 exec/s: 868429 rss: 43Mb L: 10/133 MS: 2 ShuffleBytes-EraseBytes-
#57312509	NEW    cov: 448 ft: 846 corp: 223/8681b lim: 4096 exec/s: 868371 rss: 43Mb L: 95/133 MS: 2 ChangeASCIIInt-ChangeByte-
#57546349	REDUCE cov: 448 ft: 846 corp: 223/8679b lim: 4096 exec/s: 871914 rss: 43Mb L: 11/133 MS: 5 ChangeBinInt-ChangeBit-ChangeBit-ChangeByte-EraseBytes-
#59981248	REDUCE cov: 448 ft: 846 corp: 223/8677b lim: 4096 exec/s: 869293 rss: 43Mb L: 17/133 MS: 4 CopyPart-ChangeBinInt-ChangeBit-EraseBytes-
#61745895	REDUCE cov: 448 ft: 846 corp: 223/8676b lim: 4096 exec/s: 869660 rss: 43Mb L: 16/133 MS: 2 ChangeByte-EraseBytes-
#62117672	REDUCE cov: 448 ft: 846 corp: 223/8675b lim: 4096 exec/s: 874896 rss: 43Mb L: 21/133 MS: 2 EraseBytes-ChangeBinInt-
#62127301	REDUCE cov: 448 ft: 846 corp: 223/8670b lim: 4096 exec/s: 875032 rss: 43Mb L: 16/133 MS: 4 ChangeBinInt-ChangeASCIIInt-CMP-EraseBytes- DE: "U\035"-
#62214458	REDUCE cov: 448 ft: 846 corp: 223/8669b lim: 4096 exec/s: 876259 rss: 43Mb L: 15/133 MS: 2 ChangeByte-EraseBytes-
#62717508	REDUCE cov: 448 ft: 846 corp: 223/8668b lim: 4096 exec/s: 871076 rss: 43Mb L: 14/133 MS: 5 PersAutoDict-CrossOver-InsertByte-ChangeBinInt-EraseBytes- DE: "\002\000\000\000"-
#63227263	REDUCE cov: 448 ft: 846 corp: 223/8660b lim: 4096 exec/s: 878156 rss: 43Mb L: 87/133 MS: 5 ShuffleBytes-ChangeASCIIInt-EraseBytes-ShuffleBytes-ChangeBit-
#66043731	REDUCE cov: 448 ft: 846 corp: 223/8659b lim: 4096 exec/s: 868996 rss: 43Mb L: 94/133 MS: 3 ChangeBinInt-EraseBytes-ChangeBit-
#67108864	pulse  cov: 448 ft: 846 corp: 223/8659b lim: 4096 exec/s: 871543 rss: 43Mb
#69218198	REDUCE cov: 448 ft: 846 corp: 223/8656b lim: 4096 exec/s: 876179 rss: 43Mb L: 12/133 MS: 2 ChangeBit-CrossOver-
#71155145	REDUCE cov: 448 ft: 846 corp: 223/8655b lim: 4096 exec/s: 878458 rss: 43Mb L: 7/133 MS: 2 EraseBytes-ChangeBit-
#71477961	REDUCE cov: 448 ft: 846 corp: 223/8654b lim: 4096 exec/s: 871682 rss: 43Mb L: 11/133 MS: 1 EraseBytes-
#73850126	NEW    cov: 448 ft: 858 corp: 224/8741b lim: 4096 exec/s: 868825 rss: 43Mb L: 87/133 MS: 5 ChangeBit-ChangeBit-InsertByte-ShuffleBytes-EraseBytes-
#77233370	REDUCE cov: 448 ft: 858 corp: 224/8738b lim: 4096 exec/s: 877651 rss: 43Mb L: 9/133 MS: 4 ChangeBit-EraseBytes-ChangeBit-ChangeBinInt-
#77842426	REDUCE cov: 448 ft: 858 corp: 224/8736b lim: 4096 exec/s: 874634 rss: 43Mb L: 7/133 MS: 1 EraseBytes-
#79528990	REDUCE cov: 448 ft: 858 corp: 224/8735b lim: 4096 exec/s: 873944 rss: 43Mb L: 9/133 MS: 4 ChangeBit-ChangeByte-CMP-EraseBytes- DE: "\036\000\000\200"-
#80100107	REDUCE cov: 448 ft: 858 corp: 224/8733b lim: 4096 exec/s: 870653 rss: 43Mb L: 13/133 MS: 2 ChangeBit-EraseBytes-
#80429335	REDUCE cov: 451 ft: 861 corp: 225/8739b lim: 4096 exec/s: 874231 rss: 43Mb L: 6/133 MS: 3 CrossOver-ChangeASCIIInt-ChangeBinInt-
#81137597	REDUCE cov: 451 ft: 861 corp: 225/8738b lim: 4096 exec/s: 872447 rss: 43Mb L: 12/133 MS: 2 ChangeBinInt-EraseBytes-
#84094054	REDUCE cov: 451 ft: 861 corp: 225/8737b lim: 4096 exec/s: 875979 rss: 43Mb L: 11/133 MS: 2 ShuffleBytes-EraseBytes-
#88869012	REDUCE cov: 451 ft: 861 corp: 225/8731b lim: 4096 exec/s: 871264 rss: 43Mb L: 12/133 MS: 3 ChangeBit-EraseBytes-ChangeBinInt-
#89552358	NEW    cov: 451 ft: 862 corp: 226/8826b lim: 4096 exec/s: 877964 rss: 43Mb L: 95/133 MS: 1 CrossOver-
#97383838	REDUCE cov: 451 ft: 862 corp: 226/8824b lim: 4096 exec/s: 877331 rss: 43Mb L: 10/133 MS: 5 ShuffleBytes-EraseBytes-ChangeBit-PersAutoDict-ChangeBit- DE: "\017\000\000\000"-
#99460086	NEW    cov: 452 ft: 864 corp: 227/8832b lim: 4096 exec/s: 872456 rss: 43Mb L: 8/133 MS: 3 ChangeASCIIInt-ChangeBit-CopyPart-
#101149479	REDUCE cov: 452 ft: 864 corp: 227/8831b lim: 4096 exec/s: 871978 rss: 43Mb L: 7/133 MS: 3 EraseBytes-ChangeBinInt-InsertByte-
#104947127	REDUCE cov: 452 ft: 864 corp: 227/8830b lim: 4096 exec/s: 874559 rss: 43Mb L: 10/133 MS: 3 PersAutoDict-ChangeBit-EraseBytes- DE: "\036\000\000\200"-
#105387922	DONE   cov: 452 ft: 864 corp: 227/8830b lim: 4096 exec/s: 870974 rss: 43Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 219318
"\000\000\000\000\000\000\000]" # Uses: 209137
"\377\377\377\377\377\377\377\\" # Uses: 208309
"\037\000\000\007" # Uses: 217543
"\000\000\000\000\000\000\000\000" # Uses: 207270
"\017\000" # Uses: 219812
"O\000\000\000\000\000\000\000" # Uses: 208740
"\377\377\377\377\377\377\377\007" # Uses: 208306
"\201\000\000\023" # Uses: 216996
"\377\377\377\377\377\377\377\377" # Uses: 209027
"\000-" # Uses: 219494
"\001\011" # Uses: 218106
"\010\000\000\000" # Uses: 218156
"\033\000\000\000\000\000\000\000" # Uses: 209301
")\000\000\000\000\000\000\000" # Uses: 208937
"\001\000\000\000\000\000\000\000" # Uses: 208268
"*\003" # Uses: 219455
".\000\000\000\000\000\000\000" # Uses: 208287
"\037\000\000\020" # Uses: 217401
"\030\000" # Uses: 219746
"\001\000\000\000\000\000\000\024" # Uses: 208553
"*\004" # Uses: 219880
"\316\004" # Uses: 219490
"*U" # Uses: 219378
"\377\377\377\001" # Uses: 217415
"\017\000\000\000" # Uses: 217241
"\001\000\000\000" # Uses: 217682
"\016\004" # Uses: 219154
"\376\377\377\377\377\377\377\377" # Uses: 207434
".\003" # Uses: 218667
"\377\001" # Uses: 219268
"A\003" # Uses: 218930
"\004\012" # Uses: 218648
"3\003" # Uses: 218291
"\002\000\000\000" # Uses: 213940
"\377\377\377\032" # Uses: 214413
"\377\377\377\377\377\377\377\025" # Uses: 205651
"]\000\000\000\000\000\000\000" # Uses: 205897
"*\0030'0%\006\010+\006\001\005\005\007\002\001\026\201https://exampSe.com/1_2_" # Uses: 169992
"\002\000" # Uses: 179958
"0\010" # Uses: 179567
"\377\377\377\377\377\377\377\024" # Uses: 136758
"U\035" # Uses: 86810
"\036\000\000\200" # Uses: 51119
###### End of recommended dictionary. ######
Done 105387922 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.QUSFRaLBTV corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.DGNHiy86jN corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"\025\000\000\000\000\000\000\000" # Uses: 7400
"\377\377" # Uses: 7419
"\000\000\000\000\000\000\0002" # Uses: 7264
"\001\000\000\014" # Uses: 7298
"\201\000\000\006" # Uses: 7367
"\000\000\000\000\000\000\000\002" # Uses: 7406
"\001\000\000\000\000\000\000\021" # Uses: 7230
"\201\000" # Uses: 7378
"\375\000\000\000\000\000\000\000" # Uses: 7152
"http://example.com/foo.crl" # Uses: 7270
"\031\000\000@" # Uses: 7121
"\001\000\000\003" # Uses: 7049
"1\0350\033\006\003U\004\003\014\024pest intermediate ca" # Uses: 7019
"\013\000\000\000" # Uses: 7144
"1\0350\033\006\003U\000\003\014\024test intermediate ca" # Uses: 6989
"http://example.com/foo.c#l" # Uses: 6988
" \000\000\020" # Uses: 7022
"\377\377\377\377\377\377\377\001" # Uses: 7099
"\001\000\000\010" # Uses: 7040
"1\002\000\000\000\000\000\000" # Uses: 7110
"\004\000\000\000" # Uses: 7059
"\002\001\000\000\000\000\000\000" # Uses: 6960
"\000\000\000\200" # Uses: 7008
"\377\377\377\026" # Uses: 7088
"\200\000\000\036" # Uses: 6953
"'\000" # Uses: 7059
"\012\000" # Uses: 7040
"\000\000\000\000\000\000\000\004" # Uses: 6787
"\000\015" # Uses: 6849
"U\035%" # Uses: 6890
"\037\000\000\000\000\000\000\000" # Uses: 6737
"1\0350\033\006\003U\004\003\014\024test intermediate/ca" # Uses: 6794
"\000\000\000\003" # Uses: 6717
"\001\000\000\030" # Uses: 6626
"\200\001\000\000\000\000\000\000" # Uses: 6521
"\000\000\000\000\000\000\000\006" # Uses: 6425
"\000\000\000\022" # Uses: 6411
"\000\237" # Uses: 6539
"\000\000\000\201" # Uses: 6456
"\036\000\000\000" # Uses: 6277
"H\001\000\000\000\000\000\000" # Uses: 6105
"\001\000\000\000\000\000\000\000" # Uses: 5985
"U\250\017" # Uses: 5831
"\003\000\000\000" # Uses: 5919
"\001\000\000\000\000\000\001\336" # Uses: 5882
"+\001\000\000\000\000\000\000" # Uses: 5725
"\001\000\000\000\000\000\000\024" # Uses: 5948
"U\031\037" # Uses: 5772
"\001\000\000\000\000\000\000\222" # Uses: 5650
"\017\000\000\000\000\000\000\000" # Uses: 5525
"\015\000\000\200" # Uses: 5435
"\007\000" # Uses: 5345
"L\001\000\000\000\000\000\000" # Uses: 5131
"\377\377\377\377\377\377+\206" # Uses: 5253
"\377\377\377\377\377\377\001\014" # Uses: 5120
"-\000\000\000\000\000\000\000" # Uses: 5162
"\000\000\000\000\000\000\000\037" # Uses: 4900
"\377\377\377\377\377\377\377\002" # Uses: 4856
"\376\377\377\357" # Uses: 4796
"$\000\000\000\000\000\000\000" # Uses: 4607
"\237\035\037" # Uses: 4406
"\377\377\377\003" # Uses: 4166
"\377\377\377\377\377\377\377\003" # Uses: 3986
"?\000\000\032" # Uses: 3546
"\016\000\000\000" # Uses: 3397
"\364\377\377\377" # Uses: 3209
"\361\001\000\000\000\000\000\000" # Uses: 3107
"\001\000\000\000\000\000\001I" # Uses: 3029
"n\002\000\000\000\000\000\000" # Uses: 2733
"\022\000\000\000\000\000\000\000" # Uses: 2589
"*\003\004" # Uses: 2305
"\034\000\000\200" # Uses: 1796
"\376\377\377\377" # Uses: 1723
"\004H" # Uses: 1527
"\001'" # Uses: 1307
"\003\252\252\252\252\252\252\252" # Uses: 1047
"\361\377\377\377" # Uses: 592
"\376\377\377\376" # Uses: 17
###### End of recommended dictionary. ######
Done 12976830 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.DGNHiy86jN corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.suFkFiH9i3 corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\002\000\000\000" # Uses: 10876
"\000\000\000)" # Uses: 10927
"\360\377\377\377" # Uses: 10725
"\016\000\000\000\000\000\000\000" # Uses: 10866
"\377\013" # Uses: 10469
"a\000\000\000\000\000\000\000" # Uses: 10492
"\376\377\377\373" # Uses: 10480
"\015\000\000\000" # Uses: 10516
"\354\000\000\000\000\000\000\000" # Uses: 10432
"\377\001" # Uses: 10133
",\000\000\000\000\000\000\000" # Uses: 10122
"\001\000\000\026" # Uses: 10141
"'\000\000\000\000\000\000\000" # Uses: 10142
"\000\000\000\000\000\000\000x" # Uses: 9962
"\220\000\000\000\000\000\000\000" # Uses: 9942
"Sequenc9999999999999999" # Uses: 9751
"\377\377\377(" # Uses: 9619
"\000\000\000\000\000\000\000U" # Uses: 9744
"\001\000\000\017" # Uses: 9616
"\000\000\000\031" # Uses: 9651
"\377\377(\363\240\210\325\320" # Uses: 9447
"\377\377\377\011" # Uses: 9207
"\030\244\207\240\363)\000\000" # Uses: 9092
"0\000\000\000\000\000\000\000" # Uses: 8869
"\376\377\377\377" # Uses: 9084
"DeltaDel" # Uses: 8775
"\321\377\377\377" # Uses: 8464
"\377\377\377\377~\377\377\377" # Uses: 8505
"\230\000\000\000\000\000\000\000" # Uses: 8360
"\000m" # Uses: 8122
">\000\000\000\000\000\000\000" # Uses: 7666
"\007\000\000\000\000\000\000\000" # Uses: 7814
"Sequ-ence" # Uses: 7824
"Limited'''''" # Uses: 7712
"\231\000\000\000\000\000\000\000" # Uses: 7604
"\003\000\000\000\000\000\000\000" # Uses: 7724
")\354Cm\257\372c\322_P,\311\225\"wX\030v\366\211?\353x:\004D\246\365\347:\244\"" # Uses: 7261
"V1ersion" # Uses: 7228
"BlockedSP" # Uses: 7210
"\377\377\254\230" # Uses: 7209
"\027\000" # Uses: 7256
"Content" # Uses: 7148
"\377\377\377\377\377\377\377\006" # Uses: 7102
"\377\377\377\376" # Uses: 6781
"\000\000\000\034" # Uses: 6862
"\344|\\\322\334\213\253\264\345?\212I\203\222\002u\357o\372\254\260\211\350z,\037\276ZX_\005\355" # Uses: 6510
"\013\000\000\000\000\000\000\000" # Uses: 6585
"\204\000\000\000\000\000\000\000" # Uses: 6279
"\000\000\000\373" # Uses: 6386
"\000\000\000\000\000\000\000&" # Uses: 6332
"\303\000\000\000\000\000\000\000" # Uses: 6185
"\350\000\000\000\000\000\000\000" # Uses: 6178
"\001\001" # Uses: 6110
"\000\000\000\010" # Uses: 6004
"\365\377\377\377" # Uses: 6077
"Kit" # Uses: 5453
"\013\000" # Uses: 5306
"\000\000\000\000\000\000\000\003" # Uses: 5392
"\363\377\377\377" # Uses: 5338
"\377\377\377\177\000\000\000\000" # Uses: 4877
"\000\017" # Uses: 4858
"\001." # Uses: 4657
"Limited" # Uses: 4621
"\000\000\000\022" # Uses: 3981
"\001\007" # Uses: 3976
"\377\377\377\377\377\377\377/" # Uses: 3186
"\034\000\000\000" # Uses: 2732
"\376\377\377\361" # Uses: 2428
"Co" # Uses: 2436
"\001\000\000\000\000\000\0008" # Uses: 2303
"\357\377\377\377" # Uses: 2134
"\317\000\000\000\000\000\000\000" # Uses: 1304
"\367\377\377\377" # Uses: 1323
"\000\000\000\000\000\000\000\260" # Uses: 339
"\377\377\377." # Uses: 318
"CmntentTy" # Uses: 225
"l\000\000\000" # Uses: 164
"\360\000\000\000\000\000\000\000" # Uses: 128
###### End of recommended dictionary. ######
Done 28930118 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.suFkFiH9i3 corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.IUwVhzpb2c corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\007\035" # Uses: 3403
"H\000\000\000\000\000\000\000" # Uses: 3176
"\001\000\375\360" # Uses: 3290
"\001\000\000\000\000\000\000\004" # Uses: 3140
"5\000\000\000\000\000\000\000" # Uses: 3103
"\006\000" # Uses: 3093
"\000\000\000\000\000\000\000\024" # Uses: 3018
"\001\000\000\000\000\000\000\000" # Uses: 2831
"\000\023" # Uses: 3158
"\370\375\000\000" # Uses: 2967
"\023\000\000\000\000\000\000\000" # Uses: 2944
"\377\377\377\377\377\377\377\010" # Uses: 2992
"\377\021" # Uses: 2924
"\375\320" # Uses: 3002
"\321\375" # Uses: 2761
"1\000\000\000\000\000\000\000" # Uses: 2874
"\376\377" # Uses: 2823
"\022\000\000\000\000\000\000\000" # Uses: 2673
"\376\377\000\000" # Uses: 2768
"\376\321\000\000" # Uses: 2795
"Y\000\000\000\000\000\000\000" # Uses: 2694
"\200\000\000\000" # Uses: 2661
"U\000\000\000\000\000\000\000" # Uses: 2706
"\011\000" # Uses: 2727
"\377\377\377\377\377\377\377\021" # Uses: 2662
"\224\374\000\000" # Uses: 2623
"\012\000\000\000\000\000\000\000" # Uses: 2528
"\377\377\377\377\377\377\377\027" # Uses: 2498
"6\000\000\000\000\000\000\000" # Uses: 2442
"\036\374" # Uses: 2588
"5\201" # Uses: 2443
"\000\000DD" # Uses: 2311
"\377\377\377\377\377\377\377)" # Uses: 2305
"\001\001" # Uses: 2287
"\007'" # Uses: 2207
"\001\000\000\000" # Uses: 2227
"A\000\000\017" # Uses: 2194
"\001\000\000\000\000\000\000 " # Uses: 2116
"65\000\000" # Uses: 2252
"\003\001" # Uses: 2142
"\000\000\000\000\000\000\001\013" # Uses: 2110
"\237\227\000\000" # Uses: 2060
"\007\006" # Uses: 2024
"\257\000\000\000\000\000\000\000" # Uses: 2037
"\000\000\000\000\000\000\000\240" # Uses: 2076
"I\013" # Uses: 2084
"70" # Uses: 1896
"\377\004" # Uses: 1854
"\001\000\000\000\000\000\000\003" # Uses: 1782
"\001\000\000\000\000\000\000*" # Uses: 1734
"\314\313" # Uses: 1726
"\001\000\377\376" # Uses: 1747
"\000\000\000\030" # Uses: 1594
"\301\000\000\036" # Uses: 1532
"1\004" # Uses: 1536
"\001\000\000\017" # Uses: 1425
"\0102" # Uses: 1440
"W\000\000\000\000\000\000\000" # Uses: 1342
"\377\377\374\360" # Uses: 1400
"\006\006\000\000" # Uses: 1297
"\377\377\377\377\377\377\377\035" # Uses: 1262
"\001\006" # Uses: 1088
"\013\000\000@" # Uses: 946
"\374\320" # Uses: 971
"\037\000\000\000" # Uses: 858
"\002\030\000\000" # Uses: 795
"[\000\000\000\000\000\000\000" # Uses: 646
"\334\000\000\000\000\000\000\000" # Uses: 684
"\001\000\000\000\000\000\0009" # Uses: 636
"\377\377\377\377\377\377\377\007" # Uses: 627
"60" # Uses: 580
"\001\000\3778" # Uses: 436
"\027!" # Uses: 329
"\000\000\000\000\000\000\0002" # Uses: 338
"\001\000\000\000\000\000\000?" # Uses: 205
"/\000\000\000\000\000\000\000" # Uses: 228
"\377\377\377\377\377\377\377[" # Uses: 79
"14" # Uses: 94
###### End of recommended dictionary. ######
Done 6666631 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.IUwVhzpb2c corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.ErIBXEyfZF corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 39
```
#1675548	REDUCE cov: 2073 ft: 13363 corp: 3130/368Kb lim: 558 exec/s: 44093 rss: 42Mb L: 41/558 MS: 1 EraseBytes-
#1675609	REDUCE cov: 2073 ft: 13363 corp: 3130/368Kb lim: 558 exec/s: 44094 rss: 42Mb L: 24/558 MS: 1 EraseBytes-
#1675653	NEW    cov: 2073 ft: 13364 corp: 3131/368Kb lim: 558 exec/s: 44096 rss: 42Mb L: 503/558 MS: 4 CopyPart-PersAutoDict-PersAutoDict-ChangeBinInt- DE: "fE00oamst"-"fe00"-
#1675854	REDUCE cov: 2073 ft: 13364 corp: 3131/368Kb lim: 558 exec/s: 44101 rss: 42Mb L: 28/558 MS: 1 EraseBytes-
#1675960	NEW    cov: 2073 ft: 13365 corp: 3132/369Kb lim: 558 exec/s: 44104 rss: 42Mb L: 514/558 MS: 1 CopyPart-
#1676246	REDUCE cov: 2073 ft: 13365 corp: 3132/369Kb lim: 558 exec/s: 44111 rss: 42Mb L: 155/558 MS: 1 EraseBytes-
#1676597	REDUCE cov: 2073 ft: 13365 corp: 3132/369Kb lim: 558 exec/s: 44120 rss: 42Mb L: 315/558 MS: 1 EraseBytes-
#1676824	REDUCE cov: 2073 ft: 13365 corp: 3132/369Kb lim: 558 exec/s: 44126 rss: 42Mb L: 126/558 MS: 2 ChangeBit-EraseBytes-
#1676955	NEW    cov: 2074 ft: 13370 corp: 3133/369Kb lim: 558 exec/s: 44130 rss: 42Mb L: 287/558 MS: 1 ChangeBit-
#1677037	REDUCE cov: 2074 ft: 13370 corp: 3133/369Kb lim: 558 exec/s: 44132 rss: 42Mb L: 12/558 MS: 2 ChangeASCIIInt-EraseBytes-
#1677245	REDUCE cov: 2074 ft: 13370 corp: 3133/369Kb lim: 558 exec/s: 44138 rss: 42Mb L: 10/558 MS: 3 ShuffleBytes-InsertByte-EraseBytes-
#1677515	REDUCE cov: 2074 ft: 13370 corp: 3133/369Kb lim: 558 exec/s: 44145 rss: 42Mb L: 224/558 MS: 5 ChangeASCIIInt-ChangeASCIIInt-CMP-CopyPart-EraseBytes- DE: "l\000\000\261\000"-
#1677821	REDUCE cov: 2074 ft: 13370 corp: 3133/369Kb lim: 558 exec/s: 44153 rss: 42Mb L: 68/558 MS: 1 EraseBytes-
#1678641	NEW    cov: 2074 ft: 13371 corp: 3134/370Kb lim: 558 exec/s: 44174 rss: 42Mb L: 415/558 MS: 5 InsertByte-ChangeByte-CopyPart-CMP-ChangeBinInt- DE: "::1"-
#1678713	REDUCE cov: 2074 ft: 13377 corp: 3135/370Kb lim: 558 exec/s: 44176 rss: 42Mb L: 525/558 MS: 2 PersAutoDict-CopyPart- DE: "\033\000"-
#1679240	REDUCE cov: 2074 ft: 13378 corp: 3136/371Kb lim: 558 exec/s: 44190 rss: 42Mb L: 542/558 MS: 2 CopyPart-CopyPart-
#1679293	REDUCE cov: 2074 ft: 13380 corp: 3137/371Kb lim: 558 exec/s: 44191 rss: 42Mb L: 250/558 MS: 3 EraseBytes-ChangeBinInt-CrossOver-
#1679300	REDUCE cov: 2074 ft: 13380 corp: 3137/371Kb lim: 558 exec/s: 44192 rss: 42Mb L: 159/558 MS: 2 ChangeByte-EraseBytes-
#1679328	REDUCE cov: 2074 ft: 13382 corp: 3138/371Kb lim: 558 exec/s: 44192 rss: 42Mb L: 428/558 MS: 3 ChangeBinInt-CrossOver-ChangeByte-
#1679364	REDUCE cov: 2074 ft: 13382 corp: 3138/371Kb lim: 558 exec/s: 44193 rss: 42Mb L: 49/558 MS: 1 EraseBytes-
#1679725	REDUCE cov: 2074 ft: 13382 corp: 3138/371Kb lim: 558 exec/s: 44203 rss: 42Mb L: 333/558 MS: 1 EraseBytes-
#1679763	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44204 rss: 42Mb L: 226/558 MS: 3 CrossOver-CrossOver-CrossOver-
#1679779	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44204 rss: 42Mb L: 31/558 MS: 1 EraseBytes-
#1679815	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44205 rss: 42Mb L: 139/558 MS: 1 EraseBytes-
#1680001	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44210 rss: 42Mb L: 66/558 MS: 1 EraseBytes-
#1680112	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44213 rss: 42Mb L: 135/558 MS: 1 EraseBytes-
#1680118	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44213 rss: 42Mb L: 59/558 MS: 1 EraseBytes-
#1680434	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44221 rss: 42Mb L: 76/558 MS: 1 EraseBytes-
#1680478	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44223 rss: 42Mb L: 223/558 MS: 4 ChangeBit-ChangeByte-CopyPart-EraseBytes-
#1680517	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44224 rss: 42Mb L: 18/558 MS: 4 PersAutoDict-ChangeASCIIInt-ShuffleBytes-EraseBytes- DE: "8\000\000\000\000\000\000\000"-
#1680643	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44227 rss: 42Mb L: 161/558 MS: 1 EraseBytes-
#1681029	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44237 rss: 42Mb L: 191/558 MS: 1 EraseBytes-
#1681525	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44250 rss: 42Mb L: 65/558 MS: 1 EraseBytes-
#1681616	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44253 rss: 42Mb L: 88/558 MS: 1 EraseBytes-
#1681687	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44254 rss: 42Mb L: 94/558 MS: 1 EraseBytes-
#1681990	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44262 rss: 42Mb L: 135/558 MS: 3 ShuffleBytes-EraseBytes-ShuffleBytes-
#1682368	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44272 rss: 42Mb L: 262/558 MS: 3 ChangeByte-EraseBytes-ChangeBit-
#1682431	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44274 rss: 42Mb L: 125/558 MS: 3 ChangeByte-CMP-EraseBytes- DE: "128"-
#1682507	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44276 rss: 42Mb L: 313/558 MS: 1 EraseBytes-
#1682723	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44282 rss: 42Mb L: 210/558 MS: 1 EraseBytes-
#1682785	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44283 rss: 42Mb L: 399/558 MS: 2 ChangeByte-EraseBytes-
#1683111	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44292 rss: 42Mb L: 161/558 MS: 1 EraseBytes-
#1683272	REDUCE cov: 2074 ft: 13386 corp: 3139/371Kb lim: 558 exec/s: 44296 rss: 42Mb L: 9/558 MS: 1 EraseBytes-
#1683284	NEW    cov: 2074 ft: 13389 corp: 3140/372Kb lim: 558 exec/s: 44296 rss: 42Mb L: 441/558 MS: 2 CopyPart-CopyPart-
#1683495	REDUCE cov: 2074 ft: 13389 corp: 3140/372Kb lim: 558 exec/s: 44302 rss: 42Mb L: 10/558 MS: 1 EraseBytes-
#1683566	REDUCE cov: 2074 ft: 13389 corp: 3140/372Kb lim: 558 exec/s: 44304 rss: 42Mb L: 22/558 MS: 1 EraseBytes-
#1683766	REDUCE cov: 2074 ft: 13389 corp: 3140/372Kb lim: 558 exec/s: 44309 rss: 42Mb L: 13/558 MS: 5 ShuffleBytes-ChangeBinInt-InsertByte-ChangeASCIIInt-EraseBytes-
#1683807	REDUCE cov: 2074 ft: 13389 corp: 3140/372Kb lim: 558 exec/s: 44310 rss: 42Mb L: 155/558 MS: 1 EraseBytes-

thread '<unnamed>' (5157) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5157== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 2 CMP-InsertRepeatedBytes- DE: "\000\000\000\000\000\000\000\013"-; base unit: 7b4aa76763d3eb121154c202336a169605638731
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-3755933a1efd197a233393ca933f255ad5bd2e40

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-3755933a1efd197a233393ca933f255ad5bd2e40

Output of `std::fmt::Debug`:

	[49, 234, 234, 234, 234, 46, 48, 50, 32, 99, 10, 49, 50, 55, 46, 44, 53, 46, 44, 99, 53, 46, 48, 46, 32, 32, 53, 46, 48, 48, 46, 102, 195, 179, 195, 179, 46, 116, 45, 102, 45, 118, 103, 97, 46, 120, 110, 45, 45, 0, 0, 0, 0, 0, 0, 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 64, 103, 0, 33, 102, 110, 45, 45, 102, 45, 118, 103, 115, 116, 99, 104, 101, 105, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 86, 76, 76, 76, 77, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 0, 33, 102, 110, 45, 45, 102, 45, 118, 103, 115, 116, 99, 104, 101, 105, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 86, 76, 76, 76, 76, 76, 76, 102, 199, 179, 32, 32, 108, 50, 32, 53, 58]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-3755933a1efd197a233393ca933f255ad5bd2e40

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-3755933a1efd197a233393ca933f255ad5bd2e40

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.ErIBXEyfZF corpus/dns_hosts_parse`
```
reasons:
```
15092-#1683766	REDUCE cov: 2074 ft: 13389 corp: 3140/372Kb lim: 558 exec/s: 44309 rss: 42Mb L: 13/558 MS: 5 ShuffleBytes-ChangeBinInt-InsertByte-ChangeASCIIInt-EraseBytes-
15093-#1683807	REDUCE cov: 2074 ft: 13389 corp: 3140/372Kb lim: 558 exec/s: 44310 rss: 42Mb L: 155/558 MS: 1 EraseBytes-
15094-
15095:thread '<unnamed>' (5157) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
15096-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
15097-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
15098-==5157== ERROR: libFuzzer: deadly signal
15099-NOTE: libFuzzer has rudimentary signal handlers.
15100-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
15101-SUMMARY: libFuzzer: deadly signal
15102-MS: 2 CMP-InsertRepeatedBytes- DE: "\000\000\000\000\000\000\000\013"-; base unit: 7b4aa76763d3eb121154c202336a169605638731
15103-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-3755933a1efd197a233393ca933f255ad5bd2e40
15104-
15105-────────────────────────────────────────────────────────────────────────────────
15106-
15107-Failing input:
15108-
15109-	artifacts/dns_hosts_parse/crash-3755933a1efd197a233393ca933f255ad5bd2e40
15110-
15111-Output of `std::fmt::Debug`:
15112-
15113-	[49, 234, 234, 234, 234, 46, 48, 50, 32, 99, 10, 49, 50, 55, 46, 44, 53, 46, 44, 99, 53, 46, 48, 46, 32, 32, 53, 46, 48, 48, 46, 102, 195, 179, 195, 179, 46, 116, 45, 102, 45, 118, 103, 97, 46, 120, 110, 45, 45, 0, 0, 0, 0, 0, 0, 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 64, 103, 0, 33, 102, 110, 45, 45, 102, 45, 118, 103, 115, 116, 99, 104, 101, 105, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 86, 76, 76, 76, 77, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 0, 33, 102, 110, 45, 45, 102, 45, 118, 103, 115, 116, 99, 104, 101, 105, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 76, 86, 76, 76, 76, 76, 76, 76, 102, 199, 179, 32, 32, 108, 50, 32, 53, 58]
15114-
15115-Reproduce with:
15116-
15117-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-3755933a1efd197a233393ca933f255ad5bd2e40
15118-
15119-Minimize test case with:
15120-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.IjlntLt0X6 corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#302397	REDUCE cov: 44 ft: 64 corp: 24/601b lim: 2815 exec/s: 0 rss: 42Mb L: 197/197 MS: 3 ChangeBit-CrossOver-EraseBytes-
#330188	REDUCE cov: 44 ft: 64 corp: 24/598b lim: 3090 exec/s: 0 rss: 42Mb L: 194/194 MS: 1 EraseBytes-
#386185	REDUCE cov: 44 ft: 64 corp: 24/594b lim: 3640 exec/s: 0 rss: 42Mb L: 20/194 MS: 2 EraseBytes-CopyPart-
#463709	REDUCE cov: 44 ft: 64 corp: 24/589b lim: 4096 exec/s: 0 rss: 42Mb L: 189/189 MS: 4 CopyPart-EraseBytes-ShuffleBytes-InsertByte-
#468840	REDUCE cov: 44 ft: 64 corp: 24/582b lim: 4096 exec/s: 0 rss: 42Mb L: 182/182 MS: 1 EraseBytes-
#476652	REDUCE cov: 44 ft: 64 corp: 24/581b lim: 4096 exec/s: 0 rss: 42Mb L: 61/182 MS: 2 CMP-EraseBytes- DE: "\001\000"-
#502901	REDUCE cov: 44 ft: 64 corp: 24/580b lim: 4096 exec/s: 0 rss: 42Mb L: 19/182 MS: 4 InsertByte-InsertByte-CrossOver-EraseBytes-
#533034	REDUCE cov: 44 ft: 64 corp: 24/578b lim: 4096 exec/s: 0 rss: 42Mb L: 33/182 MS: 3 InsertRepeatedBytes-CopyPart-EraseBytes-
#534040	REDUCE cov: 44 ft: 64 corp: 24/576b lim: 4096 exec/s: 0 rss: 42Mb L: 31/182 MS: 1 EraseBytes-
#536130	REDUCE cov: 44 ft: 64 corp: 24/574b lim: 4096 exec/s: 0 rss: 42Mb L: 29/182 MS: 5 CrossOver-ChangeBinInt-EraseBytes-PersAutoDict-InsertByte- DE: "\377\377"-
#557942	REDUCE cov: 44 ft: 64 corp: 24/573b lim: 4096 exec/s: 0 rss: 42Mb L: 15/182 MS: 2 ChangeByte-EraseBytes-
#581003	REDUCE cov: 44 ft: 64 corp: 24/566b lim: 4096 exec/s: 0 rss: 42Mb L: 175/175 MS: 1 EraseBytes-
#599102	REDUCE cov: 44 ft: 64 corp: 24/565b lim: 4096 exec/s: 0 rss: 42Mb L: 22/175 MS: 4 EraseBytes-ChangeBit-ChangeBinInt-InsertByte-
#608990	REDUCE cov: 44 ft: 64 corp: 24/564b lim: 4096 exec/s: 0 rss: 42Mb L: 32/175 MS: 3 ChangeBit-EraseBytes-CopyPart-
#623255	REDUCE cov: 44 ft: 64 corp: 24/563b lim: 4096 exec/s: 0 rss: 42Mb L: 32/175 MS: 5 ChangeByte-CrossOver-ChangeBit-ChangeBit-EraseBytes-
#661524	REDUCE cov: 44 ft: 64 corp: 24/562b lim: 4096 exec/s: 0 rss: 42Mb L: 60/175 MS: 4 EraseBytes-ShuffleBytes-CopyPart-CopyPart-
#699561	REDUCE cov: 44 ft: 64 corp: 24/561b lim: 4096 exec/s: 0 rss: 42Mb L: 18/175 MS: 2 EraseBytes-CopyPart-
#896460	REDUCE cov: 44 ft: 64 corp: 24/559b lim: 4096 exec/s: 0 rss: 42Mb L: 20/175 MS: 4 ChangeBinInt-InsertByte-EraseBytes-CrossOver-
#896627	REDUCE cov: 44 ft: 64 corp: 24/558b lim: 4096 exec/s: 0 rss: 42Mb L: 19/175 MS: 2 EraseBytes-InsertByte-
#923191	REDUCE cov: 44 ft: 64 corp: 24/557b lim: 4096 exec/s: 0 rss: 42Mb L: 23/175 MS: 4 CopyPart-ChangeBinInt-ChangeByte-EraseBytes-
#1028137	REDUCE cov: 44 ft: 64 corp: 24/554b lim: 4096 exec/s: 0 rss: 42Mb L: 172/172 MS: 1 EraseBytes-
#1048187	REDUCE cov: 44 ft: 64 corp: 24/552b lim: 4096 exec/s: 0 rss: 42Mb L: 21/172 MS: 5 ChangeBinInt-EraseBytes-PersAutoDict-PersAutoDict-CrossOver- DE: "\001\000\000\000"-"\377\377"-
#1081965	REDUCE cov: 44 ft: 64 corp: 24/547b lim: 4096 exec/s: 0 rss: 42Mb L: 167/167 MS: 3 ChangeBit-CrossOver-EraseBytes-
#1156219	REDUCE cov: 44 ft: 64 corp: 24/541b lim: 4096 exec/s: 0 rss: 42Mb L: 161/161 MS: 4 EraseBytes-ChangeBinInt-InsertByte-CrossOver-
#1160220	REDUCE cov: 44 ft: 64 corp: 24/540b lim: 4096 exec/s: 0 rss: 42Mb L: 160/160 MS: 1 EraseBytes-
#1171602	REDUCE cov: 44 ft: 64 corp: 24/539b lim: 4096 exec/s: 0 rss: 42Mb L: 159/159 MS: 2 ShuffleBytes-EraseBytes-
#1182274	REDUCE cov: 44 ft: 64 corp: 24/533b lim: 4096 exec/s: 0 rss: 42Mb L: 153/153 MS: 2 ShuffleBytes-EraseBytes-
#1190030	REDUCE cov: 44 ft: 64 corp: 24/530b lim: 4096 exec/s: 0 rss: 42Mb L: 150/150 MS: 1 EraseBytes-
#1197876	REDUCE cov: 44 ft: 64 corp: 24/529b lim: 4096 exec/s: 0 rss: 42Mb L: 149/149 MS: 1 EraseBytes-
#1204752	REDUCE cov: 44 ft: 64 corp: 24/525b lim: 4096 exec/s: 0 rss: 42Mb L: 145/145 MS: 1 EraseBytes-
#1223350	REDUCE cov: 44 ft: 64 corp: 24/521b lim: 4096 exec/s: 0 rss: 42Mb L: 141/141 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\377\377"-
#1236584	REDUCE cov: 44 ft: 64 corp: 24/519b lim: 4096 exec/s: 0 rss: 42Mb L: 139/139 MS: 4 EraseBytes-InsertByte-ChangeBit-CopyPart-
#1242197	REDUCE cov: 44 ft: 64 corp: 24/516b lim: 4096 exec/s: 0 rss: 42Mb L: 136/136 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#1247504	REDUCE cov: 44 ft: 64 corp: 24/501b lim: 4096 exec/s: 0 rss: 42Mb L: 121/121 MS: 2 EraseBytes-InsertByte-
#1253375	REDUCE cov: 44 ft: 64 corp: 24/494b lim: 4096 exec/s: 0 rss: 42Mb L: 114/114 MS: 1 EraseBytes-
#1381535	REDUCE cov: 44 ft: 64 corp: 24/488b lim: 4096 exec/s: 0 rss: 42Mb L: 108/108 MS: 5 ShuffleBytes-PersAutoDict-ChangeBit-EraseBytes-CopyPart- DE: "\001\000\000\000"-
#1418206	REDUCE cov: 44 ft: 64 corp: 24/487b lim: 4096 exec/s: 0 rss: 42Mb L: 31/108 MS: 1 EraseBytes-
#1440387	REDUCE cov: 44 ft: 64 corp: 24/486b lim: 4096 exec/s: 0 rss: 42Mb L: 107/107 MS: 1 EraseBytes-
#1503107	REDUCE cov: 44 ft: 64 corp: 24/485b lim: 4096 exec/s: 0 rss: 42Mb L: 17/107 MS: 5 ShuffleBytes-ChangeBinInt-EraseBytes-CrossOver-CopyPart-
#1592137	REDUCE cov: 44 ft: 64 corp: 24/484b lim: 4096 exec/s: 0 rss: 42Mb L: 106/106 MS: 5 CopyPart-CMP-ChangeByte-PersAutoDict-EraseBytes- DE: "\001\000\000\000"-"\001\000\000\000\000\000\000\000"-
#1814785	REDUCE cov: 44 ft: 64 corp: 24/477b lim: 4096 exec/s: 0 rss: 42Mb L: 53/106 MS: 3 CrossOver-ChangeBit-EraseBytes-
#1846588	REDUCE cov: 44 ft: 64 corp: 24/474b lim: 4096 exec/s: 0 rss: 42Mb L: 103/103 MS: 3 CopyPart-EraseBytes-CopyPart-
#1864996	REDUCE cov: 44 ft: 64 corp: 24/473b lim: 4096 exec/s: 0 rss: 42Mb L: 52/103 MS: 3 EraseBytes-InsertByte-InsertByte-
#1898502	REDUCE cov: 44 ft: 64 corp: 24/472b lim: 4096 exec/s: 0 rss: 42Mb L: 102/102 MS: 1 EraseBytes-
#1902548	REDUCE cov: 44 ft: 64 corp: 24/471b lim: 4096 exec/s: 0 rss: 42Mb L: 101/101 MS: 1 EraseBytes-
#2037518	REDUCE cov: 44 ft: 64 corp: 24/468b lim: 4096 exec/s: 0 rss: 42Mb L: 29/101 MS: 5 InsertByte-CrossOver-EraseBytes-CMP-CrossOver- DE: "\001\000"-
#2083406	REDUCE cov: 44 ft: 64 corp: 24/467b lim: 4096 exec/s: 0 rss: 42Mb L: 100/100 MS: 3 ShuffleBytes-CMP-EraseBytes- DE: "\001\000"-
#2091384	REDUCE cov: 44 ft: 64 corp: 24/465b lim: 4096 exec/s: 0 rss: 42Mb L: 27/100 MS: 3 ShuffleBytes-CopyPart-EraseBytes-
#2148898	REDUCE cov: 44 ft: 64 corp: 24/461b lim: 4096 exec/s: 0 rss: 42Mb L: 48/100 MS: 4 ShuffleBytes-EraseBytes-CopyPart-CrossOver-
#2153187	REDUCE cov: 44 ft: 64 corp: 24/458b lim: 4096 exec/s: 0 rss: 42Mb L: 45/100 MS: 4 ChangeBit-EraseBytes-ChangeBit-InsertByte-
#2350946	REDUCE cov: 44 ft: 64 corp: 24/457b lim: 4096 exec/s: 2350946 rss: 42Mb L: 99/99 MS: 2 EraseBytes-CrossOver-
#2443059	REDUCE cov: 44 ft: 64 corp: 24/454b lim: 4096 exec/s: 2443059 rss: 42Mb L: 96/96 MS: 3 ChangeByte-CrossOver-EraseBytes-
#2525338	REDUCE cov: 44 ft: 64 corp: 24/453b lim: 4096 exec/s: 2525338 rss: 42Mb L: 95/95 MS: 4 EraseBytes-CopyPart-CMP-EraseBytes- DE: "\001\000"-
#2558314	REDUCE cov: 44 ft: 64 corp: 24/442b lim: 4096 exec/s: 2558314 rss: 42Mb L: 84/84 MS: 1 EraseBytes-
#2690694	REDUCE cov: 44 ft: 64 corp: 24/440b lim: 4096 exec/s: 2690694 rss: 42Mb L: 29/84 MS: 5 CrossOver-CrossOver-CrossOver-EraseBytes-PersAutoDict- DE: "\001\000\000\000"-
#2691550	REDUCE cov: 44 ft: 64 corp: 24/439b lim: 4096 exec/s: 2691550 rss: 42Mb L: 83/83 MS: 1 EraseBytes-
#2727606	REDUCE cov: 44 ft: 64 corp: 24/435b lim: 4096 exec/s: 2727606 rss: 42Mb L: 25/83 MS: 1 EraseBytes-
#2748214	REDUCE cov: 44 ft: 64 corp: 24/434b lim: 4096 exec/s: 2748214 rss: 42Mb L: 24/83 MS: 3 CrossOver-EraseBytes-CopyPart-
#2802075	REDUCE cov: 44 ft: 64 corp: 24/433b lim: 4096 exec/s: 2802075 rss: 42Mb L: 82/82 MS: 1 EraseBytes-
#3189199	REDUCE cov: 44 ft: 64 corp: 24/432b lim: 4096 exec/s: 3189199 rss: 42Mb L: 23/82 MS: 4 ShuffleBytes-ChangeBit-InsertByte-EraseBytes-
#3390605	REDUCE cov: 44 ft: 64 corp: 24/431b lim: 4096 exec/s: 3390605 rss: 42Mb L: 81/81 MS: 1 EraseBytes-
#3669644	REDUCE cov: 44 ft: 64 corp: 24/429b lim: 4096 exec/s: 3669644 rss: 42Mb L: 79/79 MS: 4 ChangeByte-CrossOver-EraseBytes-EraseBytes-
#4861733	REDUCE cov: 44 ft: 64 corp: 24/428b lim: 4096 exec/s: 2430866 rss: 42Mb L: 78/78 MS: 2 EraseBytes-CopyPart-
#6381308	REDUCE cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 3190654 rss: 42Mb L: 77/77 MS: 5 CopyPart-CopyPart-EraseBytes-ChangeByte-EraseBytes-
#8388608	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 2796202 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 2396745 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 2396745 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 2396745 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 2396745 rss: 42Mb
#268435456	pulse  cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 2396745 rss: 42Mb
#288485010	DONE   cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 2384173 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\000" # Uses: 4367862
"\001\000\000\000\000\000\000\001" # Uses: 4365781
"\000\000\000\000" # Uses: 4488613
"\377\377" # Uses: 4552831
"\001\000" # Uses: 4552015
"\001\000\000\000" # Uses: 4484382
###### End of recommended dictionary. ######
Done 288485010 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.IjlntLt0X6 corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.Lx1cYnCKX0 corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#60647596	REDUCE cov: 247 ft: 691 corp: 123/24Kb lim: 4096 exec/s: 518355 rss: 42Mb L: 3158/3158 MS: 2 CMP-CopyPart- DE: "\000\213"-
#60647725	REDUCE cov: 247 ft: 691 corp: 123/24Kb lim: 4096 exec/s: 518356 rss: 42Mb L: 2842/2842 MS: 4 PersAutoDict-InsertRepeatedBytes-ChangeBit-EraseBytes- DE: "\000\213"-
#60649552	REDUCE cov: 247 ft: 691 corp: 123/23Kb lim: 4096 exec/s: 518372 rss: 42Mb L: 1702/2823 MS: 2 ChangeBit-EraseBytes-
#60660688	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 518467 rss: 42Mb L: 1269/2823 MS: 1 EraseBytes-
#60683717	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 518664 rss: 42Mb L: 1227/2823 MS: 4 PersAutoDict-PersAutoDict-ShuffleBytes-EraseBytes- DE: "'\000\000\000\000\000\000\000"-"\000\000\000\000\000\000\000\015"-
#60715498	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 518935 rss: 42Mb L: 49/2823 MS: 1 EraseBytes-
#60718310	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 518959 rss: 42Mb L: 795/2823 MS: 2 ShuffleBytes-EraseBytes-
#60761586	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 519329 rss: 42Mb L: 763/2823 MS: 1 EraseBytes-
#60785656	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 519535 rss: 42Mb L: 719/2823 MS: 5 EraseBytes-InsertByte-ChangeBit-InsertRepeatedBytes-InsertRepeatedBytes-
#61063482	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 517487 rss: 42Mb L: 716/2823 MS: 1 EraseBytes-
#61147211	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 518196 rss: 42Mb L: 2776/2808 MS: 4 ChangeByte-ShuffleBytes-EraseBytes-ChangeBit-
#62232223	REDUCE cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 518601 rss: 42Mb L: 105/2808 MS: 2 EraseBytes-ChangeBit-
#62386433	DONE   cov: 247 ft: 691 corp: 123/22Kb lim: 4096 exec/s: 515590 rss: 42Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 98360
"/\000\000\000\000\000\000\000" # Uses: 98378
"\377\377\377\377" # Uses: 98721
"\000\000\000\000\000\000\000\015" # Uses: 98625
"\001\000" # Uses: 98623
"\001\000\000\000\000\000\000\013" # Uses: 98539
"\001\000\000\000" # Uses: 98640
"\001w\000\000\000\000\000\000" # Uses: 98677
"\011\000\000\000\000\000\000\000" # Uses: 98170
"\377\377\377\377\377\377\002w" # Uses: 98024
"\373\377\377\377" # Uses: 98624
"\001\000\000\003" # Uses: 98249
"\377\377\377\377\377\377\377\377" # Uses: 98214
"\376\377\377\325" # Uses: 98000
"\376\377\377\377\377\377\377?" # Uses: 98437
"\000\000" # Uses: 98196
"\013\000\000\000\000\000\000\000" # Uses: 98400
"\376\377\377\246" # Uses: 98066
".\002\002\002\002\002\002\002" # Uses: 98557
"\377\377\377\014" # Uses: 98611
"\376\377\377\377\377\377\377\375" # Uses: 98087
"\003www\006l\300\020\300,\000\003wvw\006google\003com\000\000\221\000\001" # Uses: 91733
"\001\000\000\000\000\000\000\003" # Uses: 98572
"\000\000\000\000\000\000\340\002" # Uses: 98671
"\000\000\000\000\000\000\000\000" # Uses: 97706
"\210\000" # Uses: 98686
"\003www\006google\003com\000\000\001\000\001" # Uses: 94818
"\004name\004\306est\000\000\034\000\001" # Uses: 96929
"\001\000\000\000\000\000\000\000" # Uses: 97208
"\374\377\377\377\377\377\377\377" # Uses: 97241
"\377\377\377\377\377" # Uses: 98059
"t\000\000\000" # Uses: 97590
"\003www\006google\003com\000\000&\000\001" # Uses: 94490
"\353\377\377\377" # Uses: 97638
"\001\000\000\000\000\000\0007" # Uses: 97044
"\000\000\000t" # Uses: 96898
"#\000\000\000\000\000\000\000" # Uses: 96519
"\004name\004test\000\000\034\000\001" # Uses: 94853
"\376\377\377\375" # Uses: 95727
"\001\000\000\023" # Uses: 95324
"\001\000\000\000\000\000\000w" # Uses: 95301
"\012\000\000\000\000\000\000\000" # Uses: 94271
"B\000\000\000\000\000\000\000" # Uses: 92663
"\357\006\000\000\000\000\000\000" # Uses: 92414
"\266\000\000\000\000\000\000\000" # Uses: 91990
"\005\000\000\000\000\000\000\000" # Uses: 91638
"\377\377\377\377\377\377\377\006" # Uses: 91239
"\374\377\377\377" # Uses: 89606
"\006l\300\020\300,?\003www\006google\000\000\001\000\001" # Uses: 84508
"\003www\006google\003com\000\004\001\000\001" # Uses: 86242
"\000\000\000\000\000\000\000\007" # Uses: 89478
"\377\006" # Uses: 88117
"\004name\004teSt\000\000\034\000\001" # Uses: 83346
"\001\000\000\015" # Uses: 79981
"\377\377\377\015" # Uses: 72374
"\004name\004test\000\000#\000\000" # Uses: 72169
"\003www\006zongle\003com\000\000\001\000\001" # Uses: 68747
"\004name\004teqt\000\000\034\000\001" # Uses: 69584
"\004\377\377\377\222\004test\000\000\034\000\001" # Uses: 67617
"\000\000\000\000\001" # Uses: 67787
"\004name\004tes\001\000\000\015\000\001" # Uses: 57557
"'\000\000\000\000\000\000\000" # Uses: 39979
"\000\000\000\000" # Uses: 39147
"\000\213" # Uses: 2540
###### End of recommended dictionary. ######
Done 62386433 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.Lx1cYnCKX0 corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.jALvnzcNmf corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#8388608	pulse  cov: 101 ft: 281 corp: 60/1264b lim: 4096 exec/s: 2097152 rss: 42Mb
#8544300	REDUCE cov: 101 ft: 281 corp: 60/1262b lim: 4096 exec/s: 1708860 rss: 42Mb L: 98/132 MS: 1 EraseBytes-
#8655011	REDUCE cov: 101 ft: 296 corp: 61/1360b lim: 4096 exec/s: 1731002 rss: 42Mb L: 98/132 MS: 1 CopyPart-
#9345803	REDUCE cov: 101 ft: 296 corp: 61/1359b lim: 4096 exec/s: 1869160 rss: 42Mb L: 51/132 MS: 2 CopyPart-EraseBytes-
#9657499	REDUCE cov: 101 ft: 296 corp: 61/1358b lim: 4096 exec/s: 1931499 rss: 42Mb L: 101/132 MS: 1 EraseBytes-
#10193908	REDUCE cov: 101 ft: 296 corp: 61/1357b lim: 4096 exec/s: 1698984 rss: 42Mb L: 35/132 MS: 4 ChangeBinInt-ChangeByte-PersAutoDict-EraseBytes- DE: "\000\006"-
#10518080	REDUCE cov: 101 ft: 300 corp: 62/1392b lim: 4096 exec/s: 1753013 rss: 42Mb L: 35/132 MS: 2 CopyPart-ChangeBit-
#11000377	NEW    cov: 101 ft: 304 corp: 63/1427b lim: 4096 exec/s: 1833396 rss: 42Mb L: 35/132 MS: 2 EraseBytes-CopyPart-
#11273784	REDUCE cov: 101 ft: 304 corp: 63/1426b lim: 4096 exec/s: 1878964 rss: 42Mb L: 100/132 MS: 2 ChangeByte-EraseBytes-
#11717455	REDUCE cov: 101 ft: 304 corp: 63/1425b lim: 4096 exec/s: 1952909 rss: 42Mb L: 99/132 MS: 1 EraseBytes-
#11722616	REDUCE cov: 101 ft: 306 corp: 64/1526b lim: 4096 exec/s: 1953769 rss: 42Mb L: 101/132 MS: 1 PersAutoDict- DE: "\000\006"-
#12120777	REDUCE cov: 101 ft: 306 corp: 64/1524b lim: 4096 exec/s: 1731539 rss: 42Mb L: 99/132 MS: 1 EraseBytes-
#12238034	REDUCE cov: 101 ft: 306 corp: 64/1523b lim: 4096 exec/s: 1748290 rss: 42Mb L: 32/132 MS: 2 EraseBytes-ChangeBit-
#12287446	REDUCE cov: 101 ft: 306 corp: 64/1522b lim: 4096 exec/s: 1755349 rss: 42Mb L: 31/132 MS: 2 CrossOver-EraseBytes-
#12562567	REDUCE cov: 101 ft: 307 corp: 65/1620b lim: 4096 exec/s: 1794652 rss: 42Mb L: 98/132 MS: 1 EraseBytes-
#13861119	NEW    cov: 101 ft: 308 corp: 66/1771b lim: 4096 exec/s: 1732639 rss: 42Mb L: 151/151 MS: 2 ChangeBit-CopyPart-
#13861717	REDUCE cov: 101 ft: 308 corp: 66/1742b lim: 4096 exec/s: 1732714 rss: 42Mb L: 122/132 MS: 3 ShuffleBytes-CopyPart-EraseBytes-
#14015288	REDUCE cov: 101 ft: 308 corp: 66/1739b lim: 4096 exec/s: 1751911 rss: 42Mb L: 119/132 MS: 1 EraseBytes-
#14034246	REDUCE cov: 101 ft: 308 corp: 66/1736b lim: 4096 exec/s: 1754280 rss: 42Mb L: 116/132 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#15551579	REDUCE cov: 101 ft: 308 corp: 66/1735b lim: 4096 exec/s: 1727953 rss: 42Mb L: 98/132 MS: 3 CopyPart-PersAutoDict-EraseBytes- DE: "\000\006"-
#15807570	REDUCE cov: 101 ft: 308 corp: 66/1733b lim: 4096 exec/s: 1756396 rss: 42Mb L: 114/132 MS: 1 EraseBytes-
#15995562	REDUCE cov: 101 ft: 313 corp: 67/1847b lim: 4096 exec/s: 1777284 rss: 42Mb L: 114/132 MS: 2 CopyPart-CopyPart-
#16777216	pulse  cov: 101 ft: 313 corp: 67/1847b lim: 4096 exec/s: 1677721 rss: 42Mb
#18294215	NEW    cov: 101 ft: 315 corp: 68/1961b lim: 4096 exec/s: 1663110 rss: 42Mb L: 114/132 MS: 3 CMP-ChangeByte-CopyPart- DE: " \000\000\020"-
#21871837	REDUCE cov: 101 ft: 315 corp: 68/1960b lim: 4096 exec/s: 1682449 rss: 42Mb L: 7/132 MS: 2 EraseBytes-ChangeBit-
#22203225	REDUCE cov: 101 ft: 315 corp: 68/1958b lim: 4096 exec/s: 1707940 rss: 42Mb L: 19/132 MS: 3 ChangeByte-EraseBytes-ChangeBit-
#22256186	REDUCE cov: 101 ft: 315 corp: 68/1957b lim: 4096 exec/s: 1712014 rss: 42Mb L: 6/132 MS: 1 EraseBytes-
#22309252	NEW    cov: 101 ft: 319 corp: 69/2071b lim: 4096 exec/s: 1716096 rss: 42Mb L: 114/132 MS: 1 CopyPart-
#22715459	REDUCE cov: 101 ft: 319 corp: 69/2070b lim: 4096 exec/s: 1747343 rss: 42Mb L: 98/132 MS: 2 ChangeBit-CrossOver-
#23162942	REDUCE cov: 101 ft: 319 corp: 69/2063b lim: 4096 exec/s: 1654495 rss: 42Mb L: 15/132 MS: 3 EraseBytes-EraseBytes-ChangeBinInt-
#23365248	REDUCE cov: 101 ft: 319 corp: 69/2062b lim: 4096 exec/s: 1668946 rss: 42Mb L: 14/132 MS: 1 EraseBytes-
#24702226	REDUCE cov: 101 ft: 319 corp: 69/2059b lim: 4096 exec/s: 1646815 rss: 42Mb L: 6/132 MS: 3 EraseBytes-ChangeBinInt-ChangeBit-
#24742368	REDUCE cov: 101 ft: 319 corp: 69/2058b lim: 4096 exec/s: 1649491 rss: 42Mb L: 5/132 MS: 2 CopyPart-EraseBytes-
#30315887	REDUCE cov: 101 ft: 319 corp: 69/2056b lim: 4096 exec/s: 1684215 rss: 42Mb L: 19/132 MS: 3 CopyPart-ChangeBit-EraseBytes-
#32168906	REDUCE cov: 101 ft: 319 corp: 69/2055b lim: 4096 exec/s: 1693100 rss: 42Mb L: 21/132 MS: 3 ChangeByte-EraseBytes-CrossOver-
#32228942	REDUCE cov: 101 ft: 319 corp: 69/2053b lim: 4096 exec/s: 1696260 rss: 42Mb L: 19/132 MS: 1 EraseBytes-
#33554432	pulse  cov: 101 ft: 319 corp: 69/2053b lim: 4096 exec/s: 1677721 rss: 42Mb
#35743086	REDUCE cov: 101 ft: 319 corp: 69/2050b lim: 4096 exec/s: 1702051 rss: 42Mb L: 5/132 MS: 4 CrossOver-InsertByte-ChangeBit-EraseBytes-
#36751590	REDUCE cov: 101 ft: 319 corp: 69/2047b lim: 4096 exec/s: 1670526 rss: 42Mb L: 40/132 MS: 4 ChangeByte-CrossOver-CrossOver-EraseBytes-
#37713541	REDUCE cov: 101 ft: 319 corp: 69/2046b lim: 4096 exec/s: 1639719 rss: 42Mb L: 39/132 MS: 1 EraseBytes-
#40988279	REDUCE cov: 101 ft: 319 corp: 69/2045b lim: 4096 exec/s: 1639531 rss: 42Mb L: 18/132 MS: 3 ShuffleBytes-EraseBytes-ChangeBit-
#45307122	REDUCE cov: 101 ft: 319 corp: 69/2042b lim: 4096 exec/s: 1678041 rss: 42Mb L: 15/132 MS: 3 ChangeBinInt-EraseBytes-ChangeBinInt-
#48949216	REDUCE cov: 101 ft: 319 corp: 69/2038b lim: 4096 exec/s: 1631640 rss: 42Mb L: 11/132 MS: 4 EraseBytes-ChangeASCIIInt-ChangeBit-CopyPart-
#51735134	REDUCE cov: 101 ft: 319 corp: 69/2037b lim: 4096 exec/s: 1668875 rss: 42Mb L: 18/132 MS: 3 CrossOver-PersAutoDict-EraseBytes- DE: "\000\006"-
#51778528	REDUCE cov: 101 ft: 319 corp: 69/2036b lim: 4096 exec/s: 1670275 rss: 42Mb L: 17/132 MS: 4 CrossOver-EraseBytes-ChangeBit-EraseBytes-
#51781285	REDUCE cov: 101 ft: 319 corp: 69/2030b lim: 4096 exec/s: 1670364 rss: 42Mb L: 11/132 MS: 2 EraseBytes-InsertByte-
#62735045	REDUCE cov: 101 ft: 319 corp: 69/2029b lim: 4096 exec/s: 1650922 rss: 42Mb L: 4/132 MS: 5 ChangeBit-ShuffleBytes-ChangeByte-CrossOver-EraseBytes-
#63982187	REDUCE cov: 101 ft: 319 corp: 69/2026b lim: 4096 exec/s: 1683741 rss: 42Mb L: 16/132 MS: 2 EraseBytes-ChangeBinInt-
#67108864	pulse  cov: 101 ft: 319 corp: 69/2026b lim: 4096 exec/s: 1677721 rss: 42Mb
#68165550	REDUCE cov: 101 ft: 319 corp: 69/2024b lim: 4096 exec/s: 1662574 rss: 42Mb L: 9/132 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#68197994	REDUCE cov: 101 ft: 319 corp: 69/2019b lim: 4096 exec/s: 1663365 rss: 42Mb L: 16/132 MS: 4 EraseBytes-EraseBytes-ChangeBinInt-CrossOver-
#68208510	REDUCE cov: 101 ft: 319 corp: 69/2017b lim: 4096 exec/s: 1663622 rss: 42Mb L: 14/132 MS: 1 EraseBytes-
#75654570	REDUCE cov: 101 ft: 319 corp: 69/2016b lim: 4096 exec/s: 1681212 rss: 42Mb L: 13/132 MS: 5 ShuffleBytes-PersAutoDict-InsertByte-EraseBytes-CrossOver- DE: "\000\000\000\003"-
#76058111	REDUCE cov: 101 ft: 319 corp: 69/2014b lim: 4096 exec/s: 1653437 rss: 42Mb L: 11/132 MS: 1 EraseBytes-
#91118805	REDUCE cov: 101 ft: 319 corp: 69/2013b lim: 4096 exec/s: 1656705 rss: 42Mb L: 20/132 MS: 4 InsertByte-ShuffleBytes-ChangeBinInt-EraseBytes-
#100784313	REDUCE cov: 101 ft: 319 corp: 69/2009b lim: 4096 exec/s: 1652201 rss: 42Mb L: 18/132 MS: 3 EraseBytes-ChangeBit-CrossOver-
#104227157	REDUCE cov: 101 ft: 319 corp: 69/2006b lim: 4096 exec/s: 1654399 rss: 42Mb L: 12/132 MS: 4 ChangeBit-ChangeByte-EraseBytes-CrossOver-
#104299818	REDUCE cov: 101 ft: 319 corp: 69/2005b lim: 4096 exec/s: 1655552 rss: 42Mb L: 11/132 MS: 1 EraseBytes-
#108959566	REDUCE cov: 101 ft: 319 corp: 69/2002b lim: 4096 exec/s: 1650902 rss: 42Mb L: 32/132 MS: 2 ChangeBinInt-EraseBytes-
#111848577	REDUCE cov: 101 ft: 319 corp: 69/2001b lim: 4096 exec/s: 1644832 rss: 42Mb L: 18/132 MS: 5 CopyPart-EraseBytes-EraseBytes-ChangeByte-EraseBytes-
#113239633	REDUCE cov: 101 ft: 319 corp: 69/2000b lim: 4096 exec/s: 1665288 rss: 42Mb L: 17/132 MS: 1 EraseBytes-
#121681652	REDUCE cov: 101 ft: 319 corp: 69/1998b lim: 4096 exec/s: 1644346 rss: 42Mb L: 19/132 MS: 4 EraseBytes-CopyPart-ShuffleBytes-ChangeBit-
#124639879	REDUCE cov: 101 ft: 319 corp: 69/1997b lim: 4096 exec/s: 1661865 rss: 42Mb L: 32/132 MS: 2 EraseBytes-ChangeBit-
#131778579	REDUCE cov: 101 ft: 319 corp: 69/1995b lim: 4096 exec/s: 1647232 rss: 42Mb L: 9/132 MS: 5 CopyPart-CrossOver-EraseBytes-ChangeByte-ShuffleBytes-
#132800356	REDUCE cov: 101 ft: 319 corp: 69/1994b lim: 4096 exec/s: 1660004 rss: 42Mb L: 8/132 MS: 2 EraseBytes-PersAutoDict- DE: "\000\006"-
#134217728	pulse  cov: 101 ft: 319 corp: 69/1994b lim: 4096 exec/s: 1657008 rss: 42Mb
#140010162	REDUCE cov: 101 ft: 319 corp: 69/1993b lim: 4096 exec/s: 1647178 rss: 42Mb L: 10/132 MS: 5 ChangeBit-ChangeBinInt-ShuffleBytes-CMP-EraseBytes- DE: "\004\000\000\000\000\000\000\000"-
#151681134	REDUCE cov: 101 ft: 319 corp: 69/1990b lim: 4096 exec/s: 1648707 rss: 42Mb L: 13/132 MS: 2 EraseBytes-ChangeByte-
#173225378	REDUCE cov: 101 ft: 319 corp: 69/1987b lim: 4096 exec/s: 1649765 rss: 42Mb L: 19/132 MS: 4 CopyPart-ChangeBit-ChangeBit-EraseBytes-
#173299529	REDUCE cov: 101 ft: 319 corp: 69/1986b lim: 4096 exec/s: 1650471 rss: 42Mb L: 18/132 MS: 1 EraseBytes-
#198309944	DONE   cov: 101 ft: 319 corp: 69/1986b lim: 4096 exec/s: 1638925 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 3497267
"\377\377\377\377\377\377\377\025" # Uses: 3496953
"\000\000\000\003" # Uses: 3588997
"\000\006" # Uses: 3555024
" \000\000\020" # Uses: 3141733
"\004\000\000\000\000\000\000\000" # Uses: 861306
###### End of recommended dictionary. ######
Done 198309944 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.jALvnzcNmf corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.JogWRqKzeO corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\023" # Uses: 1056
"\035\000" # Uses: 1056
"G\000\000\000\000\000\000\000" # Uses: 1041
"9\000\000\000" # Uses: 1029
"Z\000\000\000" # Uses: 1059
"\375\000\000\000" # Uses: 1044
"\031\000\000\000" # Uses: 1033
"\377\377\377\377\377\377\377\016" # Uses: 1048
"\002\000" # Uses: 1009
"\000\004" # Uses: 1068
"\007\000\000\000\000\000\000\000" # Uses: 1002
"\001\000\000\000\000\000\000#" # Uses: 996
"\001\000" # Uses: 1032
"\000\000\000\000\000\000\000y" # Uses: 1020
"\001\000\000\000\000\000\000\200" # Uses: 1013
"\000\000\000\000\000\000\000\006" # Uses: 1020
"\033\000\000\000\000\000\000\000" # Uses: 968
"\001\000\000\000\000\000\000A" # Uses: 1003
"\001\000\000\000\000\000\000>" # Uses: 990
"\001\000\000\000\000\000\000Y" # Uses: 1006
"\227\000\000\000\000\000\000\000" # Uses: 928
"\001\252\252\252\252\252\252\252" # Uses: 967
"\016\000\000\000\000\000\000\000" # Uses: 964
"\001\000\000L" # Uses: 953
"\250\000\000\000\000\000\000\000" # Uses: 865
"\000\025" # Uses: 860
"\377\377\377\377\377\377\377\003" # Uses: 911
"\376\377\377\374" # Uses: 868
"\021\000\000\000\000\000\000\000" # Uses: 815
"\377\377\377\377\377\377\377\232" # Uses: 770
"t\000" # Uses: 767
"\001\001\000\000" # Uses: 800
"\000\006" # Uses: 708
"\000\000\000\000\000\000\000a" # Uses: 728
"\000\000\000\000\000\000\000\002" # Uses: 723
"\357\377\377\377" # Uses: 686
"\011\000\000\000\000\000\000\000" # Uses: 637
"\005\000\000\000\000\000\000\000" # Uses: 667
"n\000\000\000\000\000\000\000" # Uses: 671
"\377\377\377\377\377\377\377\012" # Uses: 663
"\000s" # Uses: 679
"\000J" # Uses: 631
"\010\000\000\000\000\000\000\000" # Uses: 600
"\000\011" # Uses: 611
"Z\000\000\000\000\000\000\000" # Uses: 603
"\025\000" # Uses: 624
"\004\000\000\000\000\000\000\000" # Uses: 581
",\001\000\000\000\000\000\000" # Uses: 606
"\000\000\000\016" # Uses: 584
"\002\000\000\000\000\000\000\000" # Uses: 546
"\003\252\252\252\252\252\252\252" # Uses: 582
"R\000\000\000\000\000\000\000" # Uses: 575
"\002\000\000\000\000\000\000\200" # Uses: 523
"\207\006\000\000\000\000\000\000" # Uses: 496
"\377\377\377m" # Uses: 470
"\012\000\000\000" # Uses: 498
"T\000\000\000" # Uses: 429
"\001X" # Uses: 495
"\377\006" # Uses: 455
"\377\377\377\377\377\377\377\005" # Uses: 416
"O\000\000\000" # Uses: 384
"\377\377\377\377\377\377\377 " # Uses: 390
"C\000\000\000\000\000\000\000" # Uses: 407
"\376\377\376 " # Uses: 416
"\377\377\377\377\377\377\377\006" # Uses: 377
"\027\000\000\000" # Uses: 352
"\002\252\252\252\252\252\252\252" # Uses: 287
"VUUUUUU\005" # Uses: 254
"\000\000\000\005" # Uses: 254
"\177\000\000\000\000\000\000\001" # Uses: 241
"\004\000" # Uses: 233
"\377\017" # Uses: 210
"b\000\000\000" # Uses: 210
"\252\252\252\252\252\252\252\002" # Uses: 176
"~\201\203\377" # Uses: 142
"\240\001\000\000\000\000\000\000" # Uses: 139
"\011\000\000\000" # Uses: 95
"X\000\000\000" # Uses: 39
###### End of recommended dictionary. ######
Done 1999922 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.JogWRqKzeO corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.zTv2rDZAGY corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\025\000\000\000\000\000\000\000" # Uses: 418
"\000\001" # Uses: 399
"\000\000\000\000\000\000\000\005\004\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000 \000\000\000\000\000\000\000\000\000\000\377\377\377\377\377\377\005\000\000\000\000\000\000\000\000\000\005\004\000\000\000\000\000\000\000" # Uses: 401
"\377\377\377\340" # Uses: 380
"\377\377\377\377\377\007\200\220" # Uses: 365
"\377\377\377\377\377\377\377*" # Uses: 384
"\001\000\000\000\000\000\000\002" # Uses: 379
"#\011\011\011\011\011\011\011\011" # Uses: 394
"\007\007\007\007\007\377\377" # Uses: 359
"\020\000" # Uses: 363
"\001\000\001\000" # Uses: 379
"\027\000\000\000" # Uses: 345
"\000\000\000\000\000\000\000e" # Uses: 340
"\001\000\017\340" # Uses: 364
"\023\023\023\023\023\023\023\023\023\023\023\023\023\006\006\006\006\006\006" # Uses: 327
"\013*\013\013\013\013\013\001\013\013\013" # Uses: 318
"\005\004" # Uses: 346
"\001\000\000\000\000\000\0014" # Uses: 334
" \000\000\000\000\000\000\000" # Uses: 292
"\377\377\377\377\377\377\377\367" # Uses: 302
"\377\017" # Uses: 313
"\011)\011\011\011\011\011\011\011" # Uses: 273
"\000\000\000\000\000\000\000\027" # Uses: 269
"\000\177" # Uses: 309
"\011\011\011\377\377\377\377\377\377" # Uses: 280
"\377\377\377\377\377\377\002\000" # Uses: 262
"\200\377\377\377\377\377\377\377" # Uses: 245
"\030\030\030\030\030\030\030\030f\007\007\007\007\007\007\007\007\007\007\007\007\037\000\000" # Uses: 274
"\007\015\007\030\030\030\030" # Uses: 220
"K\000\000\000" # Uses: 271
"\005\005\005\005\001" # Uses: 251
"\377\377\377\377\377\377\377," # Uses: 263
"\000\000\000\000\000\000\000\014" # Uses: 245
"\002\000\000\000\000\000\000\000" # Uses: 246
"\000\000\000\000\000\000\000\020" # Uses: 246
"\007\000\000\000\000\000\000\000" # Uses: 225
"scheme\000\0008\000\000\000\000\000\005\000\000\000\004\000\000\000\000\000\005\004\000\000\000\000\000\000\005\005\005\005\005\005\005\005\000\000\000\000\000\000\000\000\000\005\004\000\000\000\000\000\000\000" # Uses: 233
"\023\023\006\006\006\006\006\006\002$\006\006\006\006\006\006\006\006\006" # Uses: 208
"g~ip, def\255ate, br,%zstd" # Uses: 221
"\203\204\322\377" # Uses: 218
"\3770" # Uses: 224
"\367\377" # Uses: 161
"\002$\006\006\006\006" # Uses: 168
"\000\000\000\010" # Uses: 174
"\006\023\023\023\023\023" # Uses: 171
"N\000" # Uses: 166
"(\000\000\000\000\000\000\000" # Uses: 175
"e\000\000\000\000\000\000\000" # Uses: 174
"\001\000\000\000\000\000\000\005" # Uses: 174
"F\000\000\000" # Uses: 173
"\026\026\026\026\026\026\026\026\026\026@\026\026\026\026\026\026\026\026\026\026\026" # Uses: 156
"2\000\000\000" # Uses: 181
"\011\011\011\011\011)\011\011\011" # Uses: 147
"deflateec-f\233\213\234\227-" # Uses: 156
"\001\000\000\000\000\000\000]" # Uses: 144
"\000\006\000\000\000\000\000\000" # Uses: 144
"\021\000" # Uses: 168
"\000\000\000\020" # Uses: 129
"\376\377\377\377\377\377\377\037" # Uses: 153
"\004\000\000\000" # Uses: 145
"\026\000\000\026\026\026" # Uses: 112
"\377\377\377\377\377\377\377\002" # Uses: 127
"\015\000" # Uses: 136
"\006\006\006c=d" # Uses: 108
"\000\001\000\000\000\000\000\000" # Uses: 94
"\006\006\006\200\000\000" # Uses: 96
"\320\000" # Uses: 94
"TUUUUUU\005" # Uses: 96
"]\000\000\000\000\000\000\000" # Uses: 94
"\004\000" # Uses: 93
"\037\000\000\000" # Uses: 73
"\004\000\000\000\000" # Uses: 72
"\006\006\006\006\006p" # Uses: 42
"\030\030\030\030\030\377\377\377" # Uses: 27
"\177\000\000\000" # Uses: 18
"\377\377\377\377\377\037\014\371" # Uses: 9
"\000\000\000\000\000" # Uses: 6
".\000\000\000\000\000\000\000" # Uses: 0
###### End of recommended dictionary. ######
Done 1871122 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.zTv2rDZAGY corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.BDCTNLQcCe corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\003\000\000\000" # Uses: 1041
"\377\335\377\246" # Uses: 1009
"\000\000\000\000\000\000\000\013" # Uses: 982
"\034\000\000\000\000\000\000\000" # Uses: 1069
"\377\377\377\377\022\241\305%" # Uses: 1020
"\013\000\000\000\000\000\000\000" # Uses: 1000
"\202\370" # Uses: 1025
"\002\000\000\000" # Uses: 935
"\000\011" # Uses: 981
"\000Z\377\371" # Uses: 941
"\377\377\377\007" # Uses: 951
"\377\377\377\377\377\377\377\022" # Uses: 988
"\377\002\002\303" # Uses: 926
"\001d\377X" # Uses: 924
"\321\000\000\000\000\000\000\000" # Uses: 888
"\000\000\000\000\000\000\006\343" # Uses: 905
"\004UUUUUUU" # Uses: 883
"\021\000\000\000\000\000\000\000" # Uses: 954
"^\000" # Uses: 941
"\000\377\3768" # Uses: 871
"\001\000\000\000\000\000\000\015" # Uses: 843
"\001\000\000\002" # Uses: 836
"\367\377\310\000" # Uses: 885
"\000\212" # Uses: 809
"\007\001" # Uses: 824
"\034\000" # Uses: 904
"\377}" # Uses: 793
"\210\000\000\000\000\000\000\000" # Uses: 753
"\000\000\000\000\000\000\000\004" # Uses: 752
".\000" # Uses: 770
"\377\005\377\331" # Uses: 764
"\001\000\000\000\000\000\000\000" # Uses: 734
"\023\000\000\000" # Uses: 679
"\377\350\351\270" # Uses: 729
"UUUUUUU\005" # Uses: 693
"\000\000\000\000\000\000\0011" # Uses: 676
"/\001\000\000\000\000\000\000" # Uses: 665
"\177\372\372\000" # Uses: 679
"\000\003\000\000\000\000\000\000" # Uses: 670
"\005\000\000\000\000\000\000\000" # Uses: 616
"\354qo\000" # Uses: 603
"\002\000\000\000\000\000\000\000" # Uses: 595
"\000\000\000\000\000\000\002\360" # Uses: 604
"\000\000\000\032" # Uses: 593
"\000\004\000\000\000\000\000\000" # Uses: 659
" \000\000\000\000\000\000\000" # Uses: 608
"\000\002\377\366" # Uses: 595
"?\000" # Uses: 558
"\017\000\000\000\000\000\000\000" # Uses: 539
"\001\000\000\000\000\000\000\022" # Uses: 502
".\000\000\000\000\000\000\000" # Uses: 478
"p\000\000\000\000\000\000\000" # Uses: 493
"\340?" # Uses: 481
"\001\000\000\000\000\000\000\013" # Uses: 517
"\000\000\000\000\000\000\000n" # Uses: 443
"\377\377\377\377\377\377\377;" # Uses: 448
"\001\000\000\000\000\000\005\357" # Uses: 450
"\001\000\000\000\000\000\000J" # Uses: 437
"\377\377" # Uses: 460
"\026\000\000\000\000\000\000\000" # Uses: 411
"\365\000" # Uses: 391
"$\000\000\000\000\000\000\000" # Uses: 354
"\030\000\000\000" # Uses: 325
"\000\000\000\000\000\000\000x" # Uses: 299
"\00122\372" # Uses: 314
"\377\006\367\343" # Uses: 245
"\205\376\005\000" # Uses: 249
"t\001\000\000\000\000\000\000" # Uses: 213
"\264\336\336\000" # Uses: 216
"\007\000\000\000\000\000\000\000" # Uses: 182
"\005\000\000\000" # Uses: 165
"\227\376\037\000" # Uses: 130
"\377\377\377\377\377\377\377\010" # Uses: 141
"y\000\000\000\000\000\000\000" # Uses: 91
"\377\377\377\377\377\377\377\032" # Uses: 101
"\320\000\000\000\000\000\000\000" # Uses: 104
"{\305\000\000" # Uses: 36
"\235\001\001\000" # Uses: 8
###### End of recommended dictionary. ######
Done 2439407 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.BDCTNLQcCe corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.iB2bjxhhHH corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\004\007" # Uses: 594
"\005(" # Uses: 615
"L\004\000\000" # Uses: 592
"STH\000" # Uses: 594
"\274\001\000\000" # Uses: 607
"\001\000\000\000\000\000\000\005" # Uses: 600
"\005\000" # Uses: 579
"\202\002\000\000" # Uses: 548
"9\001\000\000\000\000\000\000" # Uses: 584
"\375\001" # Uses: 527
"\001\000\000\000\000\000\004\023" # Uses: 544
"\005\217" # Uses: 562
"\001\000\000\000\000\000\000e" # Uses: 540
"\017\377\377\377\377\377\377\377" # Uses: 473
"\023\000\000\000" # Uses: 527
"\000\000\003\364" # Uses: 535
"\004v" # Uses: 485
"\001\000\000\002" # Uses: 507
"(\001\000\000\000\000\000\000" # Uses: 529
"\234\001\000\000\000\000\000\000" # Uses: 502
"\361\377\377\377" # Uses: 532
"\374-" # Uses: 538
"\177\000\000\000\000\000\000\000" # Uses: 476
"\226\000\000\000\000\000\000\000" # Uses: 448
"\377\377\377\377\377\377\3779" # Uses: 462
"\000\000\000\000\000\000\0008" # Uses: 453
"\005\366" # Uses: 443
"\031\000\000\000" # Uses: 426
"=\000\000\000\000\000\000\000" # Uses: 434
"\020\377\377\377\377\377\377\377" # Uses: 418
"\377\377\0057" # Uses: 406
"\377\212" # Uses: 372
"\377\377\377\377\377\377\377V" # Uses: 415
"\001\000\000\000\000\000\000-" # Uses: 380
"\002\000" # Uses: 388
"\0201" # Uses: 373
"\011\203" # Uses: 375
"\252\252\252\252\252\252\252\002" # Uses: 350
"\000|\007e" # Uses: 401
"\271\003\000\000" # Uses: 376
"\000\000\000\000\000\000\0000" # Uses: 339
"Z\000\000\000\000\000\000\000" # Uses: 346
"\001\000\000\000\000\000\000\023" # Uses: 347
",\204" # Uses: 334
".x" # Uses: 346
"\000\000\000\000\000\000\000a" # Uses: 298
"\377\377\377\377\377\377\002\302" # Uses: 328
"\001\252\252\252\252\252\252\253" # Uses: 312
"9\000\000\000\000\000\000\000" # Uses: 316
"\001\022" # Uses: 306
"\377\004" # Uses: 302
"\377\005" # Uses: 320
"\000\000\000\000\000\000\000$" # Uses: 285
"\315\004\000\000" # Uses: 310
"x\002\000\000" # Uses: 265
"\000\000\000\000\000\000\000\013" # Uses: 279
"\000\023" # Uses: 284
"\001\000\000\000\000\000\001\213" # Uses: 243
"\000\000\000\020" # Uses: 261
"\004\006" # Uses: 255
"\251\252\252\252\252\252\252\012" # Uses: 240
"A\000\000\000\000\000\000\000" # Uses: 228
"\014\000\000\000" # Uses: 233
"\377\023" # Uses: 221
"\026\000\000\000\000\000\000\000" # Uses: 209
"\000\021" # Uses: 194
"\013\000" # Uses: 170
"\202\000\000\000\000\000\000\000" # Uses: 177
"\005\020" # Uses: 176
"J\004" # Uses: 161
"|\001\000\000" # Uses: 170
"\001\000\000\000\000\000\000\015" # Uses: 126
"\377\377\377\000" # Uses: 141
"\000\000\000\000\000\000\000\026" # Uses: 123
"\001\000\000\"" # Uses: 120
"?\001\000\000\000\000\000\000" # Uses: 66
"\000\000\0033" # Uses: 46
"~\000\000\000" # Uses: 16
###### End of recommended dictionary. ######
Done 4803325 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.iB2bjxhhHH corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.ohMPE73XTd corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#28810850	REDUCE cov: 133 ft: 576 corp: 155/14494b lim: 4096 exec/s: 274389 rss: 43Mb L: 480/1482 MS: 4 ChangeBit-CrossOver-ChangeByte-EraseBytes-
#29450891	REDUCE cov: 133 ft: 576 corp: 155/14493b lim: 4096 exec/s: 275241 rss: 43Mb L: 643/1482 MS: 1 EraseBytes-
#29659349	REDUCE cov: 133 ft: 576 corp: 155/14477b lim: 4096 exec/s: 274623 rss: 43Mb L: 83/1482 MS: 3 ChangeByte-CopyPart-EraseBytes-
#29721027	REDUCE cov: 133 ft: 576 corp: 155/14476b lim: 4096 exec/s: 275194 rss: 43Mb L: 100/1482 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#29914928	REDUCE cov: 133 ft: 576 corp: 155/14475b lim: 4096 exec/s: 274448 rss: 43Mb L: 75/1482 MS: 1 EraseBytes-
#30275751	REDUCE cov: 133 ft: 578 corp: 156/14641b lim: 4096 exec/s: 275234 rss: 43Mb L: 166/1482 MS: 3 CopyPart-ShuffleBytes-CopyPart-
#30298330	REDUCE cov: 133 ft: 578 corp: 156/14624b lim: 4096 exec/s: 275439 rss: 43Mb L: 149/1482 MS: 4 PersAutoDict-ShuffleBytes-CopyPart-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#30307461	REDUCE cov: 133 ft: 578 corp: 156/14622b lim: 4096 exec/s: 273040 rss: 43Mb L: 149/1482 MS: 1 EraseBytes-
#30330487	REDUCE cov: 133 ft: 578 corp: 156/14621b lim: 4096 exec/s: 273247 rss: 43Mb L: 148/1482 MS: 1 EraseBytes-
#30463978	REDUCE cov: 133 ft: 578 corp: 156/14619b lim: 4096 exec/s: 274450 rss: 43Mb L: 89/1482 MS: 1 EraseBytes-
#30525810	REDUCE cov: 133 ft: 578 corp: 156/14614b lim: 4096 exec/s: 275007 rss: 43Mb L: 143/1482 MS: 2 CrossOver-EraseBytes-
#30673968	REDUCE cov: 133 ft: 578 corp: 156/14608b lim: 4096 exec/s: 273874 rss: 43Mb L: 137/1482 MS: 3 ChangeASCIIInt-ChangeBinInt-EraseBytes-
#30687695	REDUCE cov: 133 ft: 578 corp: 156/14606b lim: 4096 exec/s: 273997 rss: 43Mb L: 478/1482 MS: 2 ChangeBit-EraseBytes-
#30701841	REDUCE cov: 133 ft: 578 corp: 156/14604b lim: 4096 exec/s: 274123 rss: 43Mb L: 476/1482 MS: 1 EraseBytes-
#30981942	REDUCE cov: 133 ft: 578 corp: 156/14601b lim: 4096 exec/s: 274176 rss: 43Mb L: 134/1482 MS: 1 EraseBytes-
#31043388	REDUCE cov: 133 ft: 578 corp: 156/14600b lim: 4096 exec/s: 274720 rss: 43Mb L: 133/1482 MS: 1 EraseBytes-
#31097919	REDUCE cov: 133 ft: 578 corp: 156/14599b lim: 4096 exec/s: 275202 rss: 43Mb L: 74/1482 MS: 1 EraseBytes-
#31139054	REDUCE cov: 133 ft: 578 corp: 156/14595b lim: 4096 exec/s: 275566 rss: 43Mb L: 1478/1478 MS: 5 ChangeBinInt-ChangeBit-ChangeASCIIInt-ChangeByte-EraseBytes-
#31147765	REDUCE cov: 133 ft: 578 corp: 156/14592b lim: 4096 exec/s: 275643 rss: 43Mb L: 1475/1475 MS: 1 EraseBytes-
#31549381	REDUCE cov: 133 ft: 578 corp: 156/14572b lim: 4096 exec/s: 274342 rss: 43Mb L: 113/1475 MS: 1 EraseBytes-
#31577072	REDUCE cov: 133 ft: 578 corp: 156/14565b lim: 4096 exec/s: 274583 rss: 43Mb L: 106/1475 MS: 1 EraseBytes-
#31614008	REDUCE cov: 133 ft: 578 corp: 156/14564b lim: 4096 exec/s: 274904 rss: 43Mb L: 92/1475 MS: 1 EraseBytes-
#31698825	REDUCE cov: 133 ft: 578 corp: 156/14563b lim: 4096 exec/s: 275641 rss: 43Mb L: 66/1475 MS: 2 ChangeASCIIInt-EraseBytes-
#31732562	REDUCE cov: 133 ft: 578 corp: 156/14562b lim: 4096 exec/s: 273556 rss: 43Mb L: 30/1475 MS: 2 ChangeByte-EraseBytes-
#31872592	REDUCE cov: 133 ft: 578 corp: 156/14559b lim: 4096 exec/s: 274763 rss: 43Mb L: 296/1475 MS: 5 ChangeByte-CopyPart-CMP-ChangeBit-EraseBytes- DE: "\001\011"-
#32045625	REDUCE cov: 133 ft: 578 corp: 156/14549b lim: 4096 exec/s: 273894 rss: 43Mb L: 159/1475 MS: 3 EraseBytes-CrossOver-CopyPart-
#32122495	REDUCE cov: 133 ft: 578 corp: 156/14547b lim: 4096 exec/s: 274551 rss: 43Mb L: 641/1475 MS: 5 ChangeBinInt-CMP-EraseBytes-ChangeBinInt-PersAutoDict- DE: "\377\021"-"\010\000"-
#32914016	REDUCE cov: 133 ft: 578 corp: 156/14546b lim: 4096 exec/s: 274283 rss: 43Mb L: 32/1475 MS: 1 EraseBytes-
#33134256	DONE   cov: 133 ft: 578 corp: 156/14546b lim: 4096 exec/s: 273836 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\000" # Uses: 64521
"\377\377\377\377\377\377\377\377" # Uses: 64672
"\377\377\376\277" # Uses: 67420
"\002\000\000\000\000\000\000\000" # Uses: 64500
"\377\377\377\011" # Uses: 67485
"\377\015" # Uses: 67683
"\377\377\377\377\377\377\0001" # Uses: 64852
"\377\377\377\377" # Uses: 67453
"\031\000" # Uses: 68098
"\001\000\000\031" # Uses: 67198
"\022\000\000\000" # Uses: 67319
"\000\000\377\277" # Uses: 67274
"\000\000" # Uses: 67529
"\025\000" # Uses: 68118
"\377\377\377\377\377\377\377\000" # Uses: 64321
"\001\000\000\000\000\000\000\002" # Uses: 64229
"\000\000\000\000\000\000\000\000" # Uses: 64176
"\004\000" # Uses: 67449
"\022\000\000\000\000\000\000\000" # Uses: 64690
"\001\000\000\000" # Uses: 66816
"\001\000\000l" # Uses: 67377
"\037\000\000\000\000\000\000\000" # Uses: 64025
"\376\377\376\277" # Uses: 66607
"\000\000\000\000\000\000\001\003" # Uses: 64519
"\000\000\000\000\000\001\243G" # Uses: 63683
"\001\000\000\000\000\000\0008" # Uses: 64200
"\004\000\000\000\000\000\000\000" # Uses: 63843
"\021\000\000\000" # Uses: 66900
"\003\000\000\000\000\000\000\000" # Uses: 64223
"\001\000\000j" # Uses: 66515
"\377\377" # Uses: 66915
"\001\031" # Uses: 66612
"\001\000\000\000\000\000\000\010" # Uses: 62885
"\000\000\000\000\000\000\0011" # Uses: 62812
"\010\000" # Uses: 65055
"\377\020" # Uses: 63848
"\000\000\000\271" # Uses: 59950
"u\000\000\000\000\000\000\000" # Uses: 56882
"\015\000" # Uses: 59564
"\000\016" # Uses: 58483
"\004\000\000\000" # Uses: 57223
")\000\000\000\000\000\000\000" # Uses: 53433
"\000\000\000\000\000\000\000\033" # Uses: 50905
"\021\000\000\000\000\000\000\000" # Uses: 48559
"~\000\000\000" # Uses: 48844
";\000" # Uses: 47944
"\001\011" # Uses: 2404
"\377\021" # Uses: 1963
###### End of recommended dictionary. ######
Done 33134256 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.ohMPE73XTd corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.D1wtVgZaq4 corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 121
```
"\262\003\236\216" # Uses: 479
"~\377\377\377\377\377\377\377" # Uses: 458
"proxy-authenicate" # Uses: 458
"~a" # Uses: 475
"\202\377\377\377" # Uses: 414
"conce.zt-l" # Uses: 458
"kie" # Uses: 427
"\177\377\377\377\377\377\377\377" # Uses: 390
"se#" # Uses: 415
"\261\374\037\323" # Uses: 378
"set-coet" # Uses: 359
"&pps" # Uses: 389
"\377\020" # Uses: 350
"troxy-au" # Uses: 356
"\000\000\000\000\000\000\000\003" # Uses: 348
"cent-" # Uses: 348
"\010\000\000\000\000\000\000\000" # Uses: 353
"concent-lhe" # Uses: 344
"dip\"r" # Uses: 312
"\377\377\377\020" # Uses: 373
"concenzt-length" # Uses: 316
"iche" # Uses: 335
"\007\000\000\000" # Uses: 280
"\377\377\377\201" # Uses: 327
"concentate" # Uses: 336
"uransfe" # Uses: 279
"\215\377\377\377" # Uses: 330
"\001\000\000\000\000\000\000\001" # Uses: 311
"concentnceh" # Uses: 293
"proxy-authekticate" # Uses: 300
"cogt" # Uses: 282
"\001\000\000\000\000\000\000\013" # Uses: 296
"\377\377\377\377\377\377\377\021" # Uses: 260
"kt\357O" # Uses: 262
"\377\377\377\377\377\377\377\012" # Uses: 285
"u-cnsfe" # Uses: 258
"\377\005" # Uses: 249
"\001\000\000\000\000\000\000\003" # Uses: 221
"cknnt" # Uses: 268
"concent-lhewt" # Uses: 250
"\377\377\376\233" # Uses: 231
".ate" # Uses: 248
"\377\377\377\377\377\377\377\016" # Uses: 228
"\377\377\377\365" # Uses: 214
"\001\000\000\004" # Uses: 223
"concenzt-lnegth" # Uses: 187
"\012\000\000\000" # Uses: 204
"conceut-len" # Uses: 190
"\001\000\000\032" # Uses: 211
"proxy" # Uses: 184
"concent-0lhewticate" # Uses: 156
"cancent-lt-le" # Uses: 157
"conceft" # Uses: 132
"skt" # Uses: 122
"ur" # Uses: 124
"@\000\000\000" # Uses: 108
"cncel" # Uses: 130
"clength" # Uses: 140
"proxy-atuh_" # Uses: 109
"\377\033" # Uses: 92
"cagth" # Uses: 96
"\377\377\377\307" # Uses: 96
"\251\252\252\252\252\252\252\012" # Uses: 101
"\001\000\000\012" # Uses: 87
"\377\377\377V" # Uses: 81
"locatoin" # Uses: 92
"\001\000\000\000\000\000\000\010" # Uses: 71
"\000\000\000\000\000\000\000\006" # Uses: 55
"~aconte" # Uses: 65
"VUUUUUU\005" # Uses: 70
"\377\377\377\003" # Uses: 80
"content-~ength" # Uses: 66
"set-coo" # Uses: 57
"TUUUUUU\005" # Uses: 26
"proxy-authenticroxy-authenticate" # Uses: 22
"\377\377\377\005" # Uses: 11
"ich" # Uses: 18
"concent-lhewticate" # Uses: 3
###### End of recommended dictionary. ######
Done 2015981 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.D1wtVgZaq4 corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.dRVHNHzk0c corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"F\206\245\006" # Uses: 2244
"\012\000\000\000\000\000\000\000" # Uses: 2183
"HTTP/1.1 301 Moved \371Location\377\006\377\377\377fTTP/1.1 301 Moeve" # Uses: 1945
"!ha\214\224on: ot: d" # Uses: 2109
"21111))br" # Uses: 2111
"htt-" # Uses: 2168
"httt:" # Uses: 2137
"0211" # Uses: 2168
"\375ht:H1ved" # Uses: 2052
"\364\000\000\000\000\000\000\000" # Uses: 2060
"\305\013\000\000" # Uses: 2116
"\"pivAhg 2" # Uses: 2008
"i2\321\305 32d%ose" # Uses: 1905
"ht:H1ved" # Uses: 1948
"\0024" # Uses: 1963
"htn:" # Uses: 1880
"\002\220" # Uses: 1913
"!\"pec" # Uses: 1869
"1))brp" # Uses: 1884
"\021111111" # Uses: 1793
"\022E\254\325" # Uses: 1877
"\"pi2\321\305 3 c%oseivAhg 2" # Uses: 1764
"\242\242\242\377\377" # Uses: 1767
"mContext-\031engngtt-Len\231\222h: 2" # Uses: 1717
"hion: tth: 0d" # Uses: 1842
"\002\354" # Uses: 1807
"\"iva^e" # Uses: 1729
"ioan: )" # Uses: 1710
"\377\377\377\377\377\002\\\327" # Uses: 1729
"\001-" # Uses: 1778
"\"ivave" # Uses: 1670
"\377\377\377\377\377\377\377\246" # Uses: 1529
"\377\377\377\377\377\377\377\003" # Uses: 1592
"\0014" # Uses: 1438
"2\321\305 \315\337\234\336ose" # Uses: 1415
"\377\377\377\377\377\377\377\035" # Uses: 1309
"\373#\000\000" # Uses: 1393
"\377\377\377\012" # Uses: 1272
"\004\304\264\006" # Uses: 1384
"\323\001\000\000\000\000\000\000" # Uses: 1346
"\015\000\000\000\000\000\000\000" # Uses: 1200
"codinm: K" # Uses: 1201
"\000\000\003\220" # Uses: 1241
"oh: 0ati\177n: htt/0.1 :" # Uses: 1205
"i2\321\305 3 c%osB" # Uses: 1150
"Moved" # Uses: 1189
"\001\000\000\003" # Uses: 1138
"\000\000\000\000\000\000\000\010" # Uses: 1102
"oh:  a?\217on: htt/0.1 :" # Uses: 1048
"ht: 2HCd" # Uses: 1115
"ht:H1vld" # Uses: 1118
"1ved" # Uses: 1159
"oh: 0ation: htt/0.1 :" # Uses: 1008
"\026\000\000\000" # Uses: 1054
"ph: 0ation: htt/0.1 :" # Uses: 931
"B\034" # Uses: 1016
"\001\000\000\000\000\000\000\000" # Uses: 1030
"\004thtp\313oo=." # Uses: 957
"jttp\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\357\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377kie:" # Uses: 799
"\001\000\000\000\000\000\001\314" # Uses: 951
"}\001" # Uses: 941
"-tz" # Uses: 900
"oh: 0at\217on: htt/0.1 :" # Uses: 804
"\022bP\247" # Uses: 806
"-740L" # Uses: 789
"\365\016\000\000\000\000\000\000" # Uses: 718
"98%*4" # Uses: 678
"\377\377\377\377\377\377\014\310" # Uses: 687
"\220\003" # Uses: 712
"9^\3734" # Uses: 656
"!hation: ot: :" # Uses: 553
"\004UUUUUUU" # Uses: 508
"oh: 0ation:?htt/0.1 :" # Uses: 353
"NJa6" # Uses: 231
"\001\252\252\252\252\252\252\252" # Uses: 232
"0\257\010d" # Uses: 222
"\371Loth: \377" # Uses: 212
"1 301 Md" # Uses: 94
###### End of recommended dictionary. ######
Done 4422422 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.dRVHNHzk0c corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.deiOsmhZTJ corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"-44Length: -442" # Uses: 1296
"\000\000\000\000\000\000\000\004" # Uses: 1258
"\216\246\261\016" # Uses: 1139
"1HTTP/100 OK" # Uses: 1212
"\000\005" # Uses: 1249
"~\377\377\377\377\377\377\377" # Uses: 1183
"9999999990u999999eeeeeeeeeeeeentent-Length:T O0Tr\231\232" # Uses: 1016
"\204p\357\363" # Uses: 1258
"\020M\\\012" # Uses: 1133
"-82 0" # Uses: 1159
"2HTTP/1%.1\252200 OKTTP/1" # Uses: 1132
"$\314\211W" # Uses: 1117
"\006\000" # Uses: 1165
"99" # Uses: 1075
"\250\227G(" # Uses: 1054
"9999999990u999999eeeeeeeeeegeentent-Length:T O0Tr\231\232" # Uses: 1026
"\005\000\000\000" # Uses: 1012
"\000\000\000\000\000\000\000\240" # Uses: 1063
"-37928" # Uses: 1084
"-14422" # Uses: 1069
"\376\377\377\234" # Uses: 1076
"\217\376\377\377" # Uses: 1000
"\377\377\377\007" # Uses: 929
"2H 0L2`CoK" # Uses: 943
"65" # Uses: 961
"\020\000\000\000\000\000\000\000" # Uses: 990
"V\000\000\000\000\000\000\000" # Uses: 941
"\271Q\007\000\000\000\000\000" # Uses: 931
"\377\021" # Uses: 970
"\310\254[w" # Uses: 976
"\233\377\377\377" # Uses: 892
"\376\377\377\377\377\377\377\177" # Uses: 902
"\001\000\000\000\000\000\000s" # Uses: 873
"\005\333B\016" # Uses: 825
"\002\000\000\000\000\000\000\000" # Uses: 768
"-447777700000000203892222;" # Uses: 750
"-000002868709549095930876;" # Uses: 709
"\005\000" # Uses: 663
"q\214\231\037" # Uses: 651
"\024\203\331s" # Uses: 600
"w(\026$" # Uses: 542
"we+^" # Uses: 559
"2a" # Uses: 530
"\220\037\000\000" # Uses: 521
"+u8" # Uses: 518
"\001\002" # Uses: 509
"2HTTHTTP/1.1 2ncodyng:\177" # Uses: 458
"-aek ^y" # Uses: 429
"\377\377\377\000" # Uses: 458
"-447777" # Uses: 455
"GE\340\231" # Uses: 455
"-447777700000000101946111;" # Uses: 386
"\205\000\000\000\000\000\000\000" # Uses: 419
"\377\377\377\005" # Uses: 386
"\310\007\000\000\000\000\000\000" # Uses: 412
"\000\000\000\000\000\000\000V" # Uses: 381
"\325.m\300" # Uses: 305
"Content-Leng=g\251th: \002Tra" # Uses: 290
"\001\005" # Uses: 269
"7999eeeeeeeeeeee" # Uses: 261
"4HTTP-1.1\252200 OK\014" # Uses: 277
"\006UUUUUUU" # Uses: 280
"\377\377\377\377\377\377\377\010" # Uses: 256
"$\014" # Uses: 254
"\377\377\036\220" # Uses: 236
"\322\000\000\000\000\000\000\000" # Uses: 211
"\000\000\000\004" # Uses: 194
"\377\377\377\377\377\377\377 " # Uses: 179
"i\337\011\312" # Uses: 130
"\203\000\000\000\000\000\000\000" # Uses: 152
"\350\015\000\000\000\000\000\000" # Uses: 145
"-14&422Con-7(" # Uses: 125
"Content-Leng=gth#: \002Tra" # Uses: 104
"\307\020\355\011" # Uses: 103
"2HTTP-1.1\252200 O OK" # Uses: 73
"\000\000\000\000\000\000\000]" # Uses: 79
"\013\000\000\000\000\000\000\000" # Uses: 64
"2HTTP-1.1\2522h: \002Tra" # Uses: 10
###### End of recommended dictionary. ######
Done 3000689 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.deiOsmhZTJ corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.nl9z1Q6cUg corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 121
```
"\035\000\000\000\000\000\000\000" # Uses: 72969
"\024\000\000\000\000\000\000\000" # Uses: 72739
"\015\000\000\000\000\000\000\000" # Uses: 72380
",\000\000\000\000\000\000\000" # Uses: 72157
"\013\000\000\000\000\000\000\000" # Uses: 72281
"\001~" # Uses: 72327
":\000\000\000\000\000\000\000" # Uses: 72050
"\000\002" # Uses: 72750
"\023\000" # Uses: 72233
"3\000" # Uses: 72734
"\014\000\000\000\000\000\000\000" # Uses: 72220
"\000\000\000\000\000\000\000\010" # Uses: 71711
"\000\000\000\370" # Uses: 72514
"\001\000\000\000\000\000\000d" # Uses: 71069
"chromium.org" # Uses: 69989
"\001\000\000\000\000\000\000'" # Uses: 71896
"chpomium.org" # Uses: 69492
"\007\000\000\000" # Uses: 71564
"\013\000" # Uses: 71781
"\021\000\000\000\000\000\000\000" # Uses: 71001
"?\000\000\000" # Uses: 71068
"\001\002" # Uses: 71598
"\007\000\000\000\000\000\000\000" # Uses: 71082
"cMromium.\202rg" # Uses: 69208
"\377\377\377\377\377\377\377\016" # Uses: 70723
"\001c" # Uses: 71133
"\377\000\000\000\000\000\000\000" # Uses: 70410
"chromium.or`" # Uses: 68331
"chromium.oxg" # Uses: 68338
"\225\377\377\377" # Uses: 70277
"chromiu\221.\000r\202" # Uses: 67605
"chromium.\202rg" # Uses: 67692
"\000\000\000\000\000\000\000\024" # Uses: 69615
"chiomium.org" # Uses: 66697
"\006\000" # Uses: 68783
"\376\377\377\355" # Uses: 69431
"\011\000\000\000\000\000\000\000" # Uses: 68066
"\377\377\377\360" # Uses: 68367
"\377\007" # Uses: 68631
"\032hromium.\202rg" # Uses: 65947
"c\001\000\000\000\000\000\000" # Uses: 67811
"\002\000\000\000\000\000\000\000" # Uses: 67414
"\222\000\000\000\000\000\000\000" # Uses: 67371
"\377\377\377\010" # Uses: 67788
"\012\001\000\000\000\000\000\000" # Uses: 66714
"chromium.\000\000\000" # Uses: 65014
"chromiu+.org" # Uses: 64061
"c\377\377\377" # Uses: 67396
"\271\000\000\000\000\000\000\000" # Uses: 66266
"\001\000\000H" # Uses: 66593
"\001\000\000\000\000\000\000\004" # Uses: 65569
"\375\377\377\377" # Uses: 65871
"ch-omium.org" # Uses: 63419
"bar" # Uses: 65826
"\377\377\377\001" # Uses: 65163
"\026\000\000\000\000\000\000\000" # Uses: 64993
"\001C" # Uses: 65693
"\000\000\000\000\000\000\000\377" # Uses: 64843
"@\000\000\000\000\000\000\000" # Uses: 64538
"\027\000" # Uses: 65027
"b\375\002" # Uses: 64523
"\015\000" # Uses: 64621
"\221\377\377\377" # Uses: 63271
"\373\377\377\377" # Uses: 62954
"\221\000\000\000" # Uses: 61236
"\000J" # Uses: 59198
" \001H`H`\000\000\000\000\000\000\000\201\000\000" # Uses: 55442
" \001H`H`\000\000\000\372\377\377\377\000\210\210" # Uses: 54887
"\001\000\000\000\000\000\000\020" # Uses: 50994
"doo" # Uses: 31836
"\001\000\000\000\000\000\000\377" # Uses: 29239
"\377\377\377\377\377\377\377\002" # Uses: 24763
"chromi\\m.org" # Uses: 20983
"\377\200" # Uses: 18437
"\000\000\000\360" # Uses: 6334
"\010\201\000\000" # Uses: 5998
"\001\000\000\000\000\000\000\013" # Uses: 6043
"\010\000\000\000\000\000\000\000" # Uses: 5423
###### End of recommended dictionary. ######
Done 74995882 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.nl9z1Q6cUg corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.Fjs0ZvJjLO corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 122
```
"LotAftere" # Uses: 2167
"\001\000\000\000\000\000\000\002" # Uses: 2229
"E\000\000\000\000\000\000\000" # Uses: 2144
"NotAque" # Uses: 2193
"\012\000\000\000" # Uses: 2291
"Cequence" # Uses: 2166
"\376\377\376p" # Uses: 2259
"\357\277\275\357\277\275\357\277" # Uses: 2161
"\001\000\000\001" # Uses: 2125
"\312\314\314\014" # Uses: 2135
"Cequ" # Uses: 2089
"\000\000\000\375" # Uses: 2120
"SequequeAft" # Uses: 2044
"Versiaon" # Uses: 1970
"~\377\377\377\377\377\377\370" # Uses: 2043
"descVersio" # Uses: 1932
"Su\357\277\275\357\277\275\357\277" # Uses: 1909
"$\303F(" # Uses: 2005
"nure" # Uses: 1979
"\376\377\377\362" # Uses: 1952
"\377\377\377\021" # Uses: 2004
"\001\000)\262\357fYY" # Uses: 1820
"\216\000\000\000" # Uses: 1898
"Versio" # Uses: 1794
"ContentT" # Uses: 1787
"\010\000\000\000\000\000\000\000" # Uses: 1824
"moreAfte" # Uses: 1853
"Nnce" # Uses: 1961
"sion" # Uses: 1881
"SequencotAftere" # Uses: 1713
"\001\032" # Uses: 1887
"t\000\000\000" # Uses: 1816
"R\000\000\000\000\000\000\000" # Uses: 1771
"\000\000\000\000\000\000\001\261" # Uses: 1632
"StAftere" # Uses: 1698
"\004\000" # Uses: 1858
"\377\377\377\377\377\377\000\222" # Uses: 1721
"\377\377\377\370" # Uses: 1720
"NowAce" # Uses: 1713
"VertAftere" # Uses: 1595
"\377\377\377\377(\315\235\201" # Uses: 1646
"Versimn" # Uses: 1658
"V\357\277\275rsion" # Uses: 1536
"SequeAftere" # Uses: 1538
"\001\001" # Uses: 1649
"\015\314\314\313" # Uses: 1655
"S\357\277\275\357\277\275\357\277\275" # Uses: 1558
"Blocon" # Uses: 1367
"\314\314\314\014" # Uses: 1351
"descVersi" # Uses: 1199
"BlKIer" # Uses: 1278
"Vezsion" # Uses: 1196
"$\000\000\000\000\000\000\000" # Uses: 1190
"Se+u" # Uses: 1234
"\377\377\377\377\377\377\000\216" # Uses: 1125
"\001\000\000\000\177\377\377\377" # Uses: 1120
"lVer" # Uses: 1171
"\015\000\000\000" # Uses: 1059
"BlockeondentType" # Uses: 907
"\001\000\000\000\000\000\000\004" # Uses: 947
"S\357\277\275\357\277\275\357\277\275\357\277\275nce" # Uses: 870
"Sequenbe" # Uses: 923
"NowAe" # Uses: 867
"\001\000\000\000\000\000\000E" # Uses: 834
"Sequ\357\277\275" # Uses: 764
"\377\377\377\377\377\377\377\032" # Uses: 736
"\000\000\000\000\000\000\000%" # Uses: 693
"\007\000" # Uses: 760
"\020\000" # Uses: 657
"Nowon" # Uses: 558
"NoACf" # Uses: 543
"\212\000" # Uses: 518
"\004\000\000\000" # Uses: 440
"\001\000\000." # Uses: 355
"Sequre" # Uses: 366
"\360\377\377\377" # Uses: 291
"UUU" # Uses: 53
"Sequene" # Uses: 8
###### End of recommended dictionary. ######
Done 7433360 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.Fjs0ZvJjLO corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.TKkRHLiRup corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#4450966	REDUCE cov: 187 ft: 589 corp: 98/26Kb lim: 4096 exec/s: 70650 rss: 42Mb L: 256/1600 MS: 5 ShuffleBytes-CrossOver-ChangeBit-EraseBytes-InsertRepeatedBytes-
#4452578	REDUCE cov: 187 ft: 589 corp: 98/26Kb lim: 4096 exec/s: 70675 rss: 42Mb L: 225/1600 MS: 2 CopyPart-EraseBytes-
#4856541	NEW    cov: 187 ft: 590 corp: 99/26Kb lim: 4096 exec/s: 70384 rss: 42Mb L: 96/1600 MS: 3 ShuffleBytes-ChangeByte-CopyPart-
#6050548	REDUCE cov: 187 ft: 591 corp: 100/27Kb lim: 4096 exec/s: 69546 rss: 42Mb L: 192/1600 MS: 2 CrossOver-ChangeByte-
#6063599	REDUCE cov: 187 ft: 591 corp: 100/27Kb lim: 4096 exec/s: 68904 rss: 42Mb L: 174/1600 MS: 1 EraseBytes-
#6094275	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 69253 rss: 42Mb L: 102/1600 MS: 1 EraseBytes-
#6780454	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 68489 rss: 42Mb L: 96/1600 MS: 4 ChangeByte-CopyPart-InsertRepeatedBytes-EraseBytes-
#6983946	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 68470 rss: 42Mb L: 148/1600 MS: 2 EraseBytes-InsertRepeatedBytes-
#6991060	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 68539 rss: 42Mb L: 129/1600 MS: 4 InsertRepeatedBytes-CopyPart-CrossOver-EraseBytes-
#7121033	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 68471 rss: 42Mb L: 128/1600 MS: 3 CrossOver-InsertByte-EraseBytes-
#7330211	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 68506 rss: 42Mb L: 473/1600 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#7338402	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 68583 rss: 42Mb L: 451/1600 MS: 1 EraseBytes-
#7352806	REDUCE cov: 187 ft: 591 corp: 100/26Kb lim: 4096 exec/s: 68717 rss: 42Mb L: 449/1600 MS: 4 ChangeASCIIInt-ChangeASCIIInt-InsertByte-EraseBytes-
#7398398	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 68503 rss: 42Mb L: 189/1600 MS: 2 ChangeBit-CopyPart-
#7428704	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 68784 rss: 42Mb L: 152/1600 MS: 1 EraseBytes-
#7465359	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 68489 rss: 42Mb L: 138/1600 MS: 5 ShuffleBytes-ShuffleBytes-EraseBytes-ChangeBinInt-CopyPart-
#7468692	REDUCE cov: 187 ft: 592 corp: 101/27Kb lim: 4096 exec/s: 68520 rss: 42Mb L: 448/1600 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#7474055	REDUCE cov: 187 ft: 592 corp: 101/26Kb lim: 4096 exec/s: 68569 rss: 42Mb L: 118/1600 MS: 3 CrossOver-CopyPart-EraseBytes-
#7489129	REDUCE cov: 187 ft: 592 corp: 101/26Kb lim: 4096 exec/s: 68707 rss: 42Mb L: 117/1600 MS: 4 ChangeBinInt-ShuffleBytes-ChangeBit-EraseBytes-
#7503058	NEW    cov: 187 ft: 594 corp: 102/29Kb lim: 4096 exec/s: 68209 rss: 42Mb L: 2336/2336 MS: 4 InsertRepeatedBytes-ChangeByte-InsertRepeatedBytes-CopyPart-
#7506439	REDUCE cov: 187 ft: 594 corp: 102/28Kb lim: 4096 exec/s: 68240 rss: 42Mb L: 1561/1600 MS: 1 EraseBytes-
#7516221	REDUCE cov: 187 ft: 594 corp: 102/28Kb lim: 4096 exec/s: 68329 rss: 42Mb L: 1538/1600 MS: 2 InsertRepeatedBytes-EraseBytes-
#7594122	REDUCE cov: 187 ft: 594 corp: 102/28Kb lim: 4096 exec/s: 68415 rss: 42Mb L: 114/1600 MS: 1 EraseBytes-
#7594810	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68421 rss: 42Mb L: 1122/1600 MS: 3 ChangeBinInt-PersAutoDict-EraseBytes- DE: "\377\377\377\367"-
#7623899	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68683 rss: 42Mb L: 1004/1600 MS: 4 PersAutoDict-EraseBytes-ChangeASCIIInt-InsertRepeatedBytes- DE: "\000\000\000\000\000\000\000\214"-
#7692821	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68685 rss: 42Mb L: 1492/1600 MS: 2 ChangeBinInt-EraseBytes-
#7716213	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68285 rss: 42Mb L: 1002/1600 MS: 2 ShuffleBytes-EraseBytes-
#7721100	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68328 rss: 42Mb L: 940/1600 MS: 2 ChangeASCIIInt-EraseBytes-
#7756988	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68645 rss: 42Mb L: 1337/1600 MS: 3 CMP-InsertRepeatedBytes-EraseBytes- DE: "\377\377\377\377"-
#7863026	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68374 rss: 42Mb L: 101/1600 MS: 3 CopyPart-PersAutoDict-EraseBytes- DE: "\253\252\252\252\252\252\252\012"-
#7963236	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68061 rss: 42Mb L: 1309/1600 MS: 5 EraseBytes-ChangeByte-ChangeByte-InsertByte-CrossOver-
#8034437	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68088 rss: 42Mb L: 99/1600 MS: 1 EraseBytes-
#8093597	REDUCE cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 68013 rss: 42Mb L: 1301/1600 MS: 5 EraseBytes-ChangeBinInt-InsertRepeatedBytes-ChangeBit-CrossOver-
#8217312	DONE   cov: 187 ft: 596 corp: 103/29Kb lim: 4096 exec/s: 67911 rss: 42Mb
###### Recommended dictionary. ######
"\012\252\252\252\252\252\252\252" # Uses: 17599
"\001\000\000\000" # Uses: 17431
"\000\000\000\000\000\000\000\010" # Uses: 17570
"\031\000\000\000\000\000\000\000" # Uses: 17420
"\000\000\000\000\000\000\001\257" # Uses: 17547
"\377\377\377\377" # Uses: 17586
"\000\000\000\000\000\000\000\007" # Uses: 17384
"\033\000\000\000" # Uses: 17412
"\014\000\000\000\000\000\000\000" # Uses: 17439
"@uth" # Uses: 17147
"\000\000)\367\250\317:\324" # Uses: 17523
"\377\377(\367\250\317:\324" # Uses: 17374
"\007\000\000\000\000\000\000\000" # Uses: 17217
"\335\000\000\000\000\000\000\000" # Uses: 17301
"\001\000\000\000\000\000\000\003" # Uses: 17490
"\001\000\000\000\000\000\000\000" # Uses: 17618
"\001\000" # Uses: 17380
"\017\000\000\000\000\000\000\000" # Uses: 17544
"\001\000\000\034" # Uses: 17514
"\000\000" # Uses: 17580
"\377\377" # Uses: 17255
"\000\000\000\000\000\000\000\004" # Uses: 17148
"\377\377\377\377\377\377\377\017" # Uses: 17576
"\001\000\000\020" # Uses: 17308
"uneG" # Uses: 17594
"\253\252\252\252\252\252\252\012" # Uses: 17397
"\005\000\000\000" # Uses: 17427
"\377\377\377\377\377\377\377\006" # Uses: 17296
"\377\377\377\367" # Uses: 17181
"\021\000" # Uses: 17144
"\001\000\000\000\000\000\000\002" # Uses: 17123
"\000\000\000\000\000\000\000\002" # Uses: 17228
"\001\000\000\000\000\000\000\010" # Uses: 16976
"TUUUUUU\005" # Uses: 16982
"\377\377\377\377\377\377\377\327" # Uses: 16779
"\360\377\377\377" # Uses: 16997
"\000\000\000\000\000\000\000\214" # Uses: 16869
"\377\377\377\377\377\377\377\005" # Uses: 16763
"\005UUUUUUU" # Uses: 16857
"\001\000\000\000\000\000\000\001" # Uses: 16844
"\373\012fI\000\000\000\000" # Uses: 16767
"\377\377\377\377\377\377\377\003" # Uses: 16424
"\377\377\377\377\377\377\377\333" # Uses: 16062
###### End of recommended dictionary. ######
Done 8217312 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.TKkRHLiRup corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.BXeO1tam5m corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 122
```
#9829938	REDUCE cov: 428 ft: 736 corp: 150/20Kb lim: 4096 exec/s: 82604 rss: 42Mb L: 362/2734 MS: 2 ChangeBit-EraseBytes-
#9894485	REDUCE cov: 428 ft: 736 corp: 150/20Kb lim: 4096 exec/s: 82454 rss: 42Mb L: 298/2734 MS: 2 CopyPart-EraseBytes-
#9915961	REDUCE cov: 428 ft: 736 corp: 150/20Kb lim: 4096 exec/s: 82633 rss: 42Mb L: 528/2734 MS: 1 EraseBytes-
#9923696	DONE   cov: 428 ft: 736 corp: 150/20Kb lim: 4096 exec/s: 82014 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 18323
"\000\000\000\000" # Uses: 17966
"\000\021" # Uses: 18401
"\377\377\377\377\377\377\377\007" # Uses: 17075
"\377\377\377\004" # Uses: 17941
"\000\000\000\000\000\000\000\025" # Uses: 17056
"wwww\277\377\377\000\002\000\000\000" # Uses: 16167
"\001\000\000\000\000\000\000\000" # Uses: 17273
"\015 \377\373\376\377\373\376\377$\377\377\377\377\004\377$\377\377\377$\377\377\377\377\004$\377\377\377\377\004" # Uses: 14194
"\003\015\005-\377" # Uses: 17711
"\000\000\000\000\000\000\000\010" # Uses: 16643
"\004/\243\000" # Uses: 17406
"\007\031\003\015\036\375\000\007\377\000\004/\243\000\000\000\000\000\000\000\000\025\000j\377j\000\201\001j" # Uses: 13774
"\377\377\377\235" # Uses: 17320
"~\377\377\377\377\377\377\370" # Uses: 16508
"\275\000\000\000\000\000\000\000" # Uses: 16436
"\377\377\377\011" # Uses: 17039
"\377\377\377\377\377\377\377\377" # Uses: 16202
"\033\000\000\000\000\000\000\000" # Uses: 15723
"G\000\000\000" # Uses: 16656
"\015U\002\377[\347\000X\257XP\257\257\257\257\347\347\000\347\347\000XP\257\257\257\257\347\347\000\000\020\001\002\347\347\347\347\257\257XP\257\257\257\257\347\347\000XP\257\347\347\347\257\257XP\257\257\257\257\347" # Uses: 11974
"\377\377\377\377\377\377\377\034" # Uses: 15837
"\377\177" # Uses: 16647
"\014\000" # Uses: 16123
"\001\000\000\000\000\000\000\015" # Uses: 14675
"\002\000\000\000\000\000\000\000" # Uses: 14558
"\000\000\000\000\000\000\000\020" # Uses: 14416
"\001\000\000\000\000\000\001R" # Uses: 14436
"\015\006\377\377\200\000" # Uses: 13848
"\177\000" # Uses: 14350
"\000\002" # Uses: 14049
"\377\377\377\177" # Uses: 13631
"\000\006" # Uses: 13772
"\377\377\377\377\000\000\000\000" # Uses: 12692
"1\377\377\377" # Uses: 13544
"\015]\001\000\000\000\000\000" # Uses: 12852
"\370\377\377\377" # Uses: 13090
"\347#######\205\001\000\000###\347\344\347\347\021\231\257\257\257\257\377#\377\377\377\377\000" # Uses: 10322
"\000\000\000\000\000\000\002(" # Uses: 12341
"\005\007\031\003\015\006" # Uses: 12197
"\001\015" # Uses: 12702
"\000\005" # Uses: 12577
"\000\000\000\030" # Uses: 12075
"\000\000\000\000\000\000\000\000" # Uses: 11565
"\347\004\377$\377\347\347\347\257\216\257\257[\001\002\377\201\377\377\377\000\000 \377\373\376\377\373\376\377$\377\377\377\377\004\377$\377\377\377$\377\377\201\377\377\377\000\377\377\015\377\377\004\373\376\015 \377\373\376\377\373" # Uses: 8633
"1!0\037\006\010+\006\001\005\005\007\031\003\015\023\002\201\001" # Uses: 10112
"\377\377\377\011\000\252\001\000\252\001" # Uses: 11103
"\257$\257\257\347\327\000\257X\234\257\257\257\347\347\000\257\257\257\257\347\347\010" # Uses: 9802
"\000\000\000\000\000\000\000\001" # Uses: 10586
"\036\001" # Uses: 11162
"\263\000\000\000" # Uses: 10528
"\023\000\000\000" # Uses: 10246
"1r0p\006\010+\006\001\005\005\007\031\003\015d\347\000\000\000\000\000\377\347\347\347\257\216\257\257[\376$\377\377\201\000\000\000\373\376\377\377\377\377\004\377\373\376\377\377\374\377\377A\377\377\377$\377\367\257\347\216" # Uses: 7112
"\347,\003\000\000\000\000\000\000\000\347\347\257\257\257;\257\377\377\377\377\377\377\377\000" # Uses: 7583
"\377\377\377\377\377\377\000\364" # Uses: 8350
"\377#" # Uses: 8541
"\001\000\000\000\000\000\000\004" # Uses: 7356
"\200\000\000\000" # Uses: 7545
"\000\025" # Uses: 7682
"\003\015j\227V\377\377\377\004VV\362\377\377\004\362\362\377r\362\357\362\007\362\362\362VV\377\357\362\007\362\362\362VV\377\377\377\004r\362\357\362\007\362\362\362V\377\377\377V\362\362\377VV\377\377\377\005\007" # Uses: 5188
"\245\000\000\000\000\000\000\000" # Uses: 6898
"+\006\001\005" # Uses: 6963
"\321\001\000\000\000\000\000\000" # Uses: 6516
"\027\000" # Uses: 6664
"\001\003" # Uses: 6215
"\333\001\000\000\000\000\000\000" # Uses: 5483
"\017\000" # Uses: 5329
"\231\001\002\377\201\377\377\377\373-\377\376\373\377\377$\377\377\377\377\377\377$ \377\377\361\377\377\253\373\376\015 \377\373\376\377\376\373\377$\377\377\377\377\377$\377\377\377\377\377\377\377\377\004$\377\373\376\377$\377" # Uses: 2598
"@\003\000\000" # Uses: 3003
"\001\000\000\000\000\000\012\202" # Uses: 2751
"1\0360\034\006\010+\006\001\005\005\007\031\003\015\020" # Uses: 2382
"\012\000\000\000" # Uses: 2394
"\226\000\377\377\377g" # Uses: 136
###### End of recommended dictionary. ######
Done 9923696 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.BXeO1tam5m corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.sKXwe6fV1N corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\0002" # Uses: 45295
"\000\000\000\000\000\000\000\021" # Uses: 45100
"\0060\004" # Uses: 45349
" \000\000\020" # Uses: 45078
"\007\000\000\200" # Uses: 45351
"\004\000\000\200" # Uses: 45260
"\004\000\000`" # Uses: 45020
"\001\011" # Uses: 45052
"\007\000\000\000" # Uses: 45053
"U\004*" # Uses: 45378
"us" # Uses: 44755
"\377\377" # Uses: 44947
"u?" # Uses: 45068
"\001\000\000\000\000\000\000\014" # Uses: 44215
"\001\000\000\033" # Uses: 44440
"U\004\016" # Uses: 44806
"\237\000\000\004" # Uses: 44358
"\002\000" # Uses: 44733
"\377\377\377\005" # Uses: 44424
"u`" # Uses: 44033
"U\004\377" # Uses: 43692
"+." # Uses: 43987
"\001\000\000\000\000\000\000\002" # Uses: 43842
"U\004\006" # Uses: 43762
"\201\000\000\001" # Uses: 43696
"\200\000\000\004" # Uses: 43409
"\001\000\000\000\000\000\000\012" # Uses: 43182
"U\004\023" # Uses: 43678
"U\206\006" # Uses: 43691
"\017\000" # Uses: 43387
"=s" # Uses: 43370
"\004U\006" # Uses: 42928
"U\004\012" # Uses: 43140
"'o" # Uses: 42952
"U\004\010" # Uses: 42596
"\003\000\000\200" # Uses: 42189
"\004\006" # Uses: 42489
"\277\000\000\031" # Uses: 42442
"\0009" # Uses: 42396
"\345\225\223" # Uses: 42173
"\022\000" # Uses: 41912
"ys" # Uses: 40490
"\023\000\000\000\000\000\000\000" # Uses: 40201
"U\004\013" # Uses: 40223
"\315\223" # Uses: 40033
"\377\377\377\377\377\377\377\205" # Uses: 39312
"\006U" # Uses: 39237
"\237\000\000\005" # Uses: 38827
"\022\000\000 " # Uses: 38281
"\025\000\000\000\000\000\000\000" # Uses: 38096
"\272\000\000\000\000\000\000\000" # Uses: 38072
"a\000\000\005" # Uses: 37979
"jp" # Uses: 36913
"\001\000\000\000\000\000\000\030" # Uses: 36755
"?\000\000\000\000\000\000\000" # Uses: 35661
"\037\000\000\025" # Uses: 34452
"\200\000" # Uses: 34518
"\011\000\000\000\000\000\000\000" # Uses: 33123
"\001\032" # Uses: 33331
"=3" # Uses: 32420
"\017\000\000 " # Uses: 30863
"\006fffffff" # Uses: 29221
"\201\000\000\010" # Uses: 28552
"\003\000\000\000\000\000\000\000" # Uses: 28378
"\300\000\000\017" # Uses: 27947
"\000\000\000\332" # Uses: 27682
"'\004\006" # Uses: 27721
"\006\000\000\000\000\000\000\000" # Uses: 24227
"\006\000\000\000" # Uses: 20738
".comcooo" # Uses: 19748
"\011\000\000\000" # Uses: 19190
"\000\000\000\013" # Uses: 18914
"\375\320" # Uses: 18277
"\022\000\000@" # Uses: 13101
"\022\000\000\000\000\000\000\000" # Uses: 9844
"\003\000\000\240" # Uses: 6806
"\201\000\000\000" # Uses: 5600
"\005\000\000\200" # Uses: 3286
###### End of recommended dictionary. ######
Done 67175097 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.sKXwe6fV1N corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.lEzlvtR4ix corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#36392834	NEW    cov: 722 ft: 1922 corp: 661/136Kb lim: 4580 exec/s: 356792 rss: 42Mb L: 82/2090 MS: 1 PersAutoDict- DE: "\000\000\000\000\000\000\000\010"-
#36689984	REDUCE cov: 722 ft: 1922 corp: 661/135Kb lim: 4580 exec/s: 356213 rss: 42Mb L: 764/2090 MS: 5 InsertRepeatedBytes-EraseBytes-ChangeBit-ChangeBit-CMP- DE: "\345\002\000\000\000\000\000\000"-
#37795311	REDUCE cov: 722 ft: 1922 corp: 661/135Kb lim: 4580 exec/s: 356559 rss: 42Mb L: 773/2090 MS: 2 PersAutoDict-EraseBytes- DE: "\356\002\000\000\000\000\000\000"-
#38207389	REDUCE cov: 722 ft: 1922 corp: 661/135Kb lim: 4580 exec/s: 353772 rss: 42Mb L: 740/2090 MS: 3 InsertByte-EraseBytes-PersAutoDict- DE: "\315\002\000\000\000\000\000\000"-
#40326784	REDUCE cov: 722 ft: 1922 corp: 661/135Kb lim: 4580 exec/s: 353743 rss: 42Mb L: 648/2090 MS: 5 PersAutoDict-ChangeBinInt-ChangeBit-EraseBytes-InsertByte- DE: "q\002\000\000\000\000\000\000"-
#40808205	NEW    cov: 722 ft: 1928 corp: 662/135Kb lim: 4580 exec/s: 351794 rss: 42Mb L: 70/2090 MS: 1 CrossOver-
#42190672	REDUCE cov: 722 ft: 1928 corp: 662/135Kb lim: 4580 exec/s: 351588 rss: 42Mb L: 280/2090 MS: 2 EraseBytes-CMP- DE: "\001\001\000\000\000\000\000\000"-
#42318302	DONE   cov: 722 ft: 1928 corp: 662/135Kb lim: 4580 exec/s: 349738 rss: 42Mb
###### Recommended dictionary. ######
"\015\000\000\000\000\000\000\000" # Uses: 85625
"\020\000\000\000\000\000\000\000" # Uses: 80271
"QNCA" # Uses: 80987
"Z\000\000\000\000\000\000\000" # Uses: 80178
"\012\000\000\000\000\000\000\000" # Uses: 80426
"\017\000\000\000\000\000\000\000" # Uses: 80277
"\001\000\000\000\000\000\000\004" # Uses: 79905
"\001\000\000\000\000\000\000\020" # Uses: 79948
"DANP" # Uses: 80495
"%\031\000;" # Uses: 80304
"a\000\000\000\000\000\000\000" # Uses: 80564
"\000\000\000\000\000\000\000x" # Uses: 80103
"\001\000\000\000\000\000\000\000" # Uses: 80144
"\377\377\377\377\377\377\377\007" # Uses: 79830
"PNCA" # Uses: 80069
"\000\000\000\000\000\000\000\014" # Uses: 79482
"\001\000\000\000\000\000\000\026" # Uses: 79576
"\377\377\377\377\377\377\377\377" # Uses: 79886
"RP\021\000" # Uses: 79798
"\000\000\000\000\000\000\000\020" # Uses: 79658
"\255\000\000\000\000\000\000\000" # Uses: 79779
"ONCA" # Uses: 79035
"\206\015\000\000" # Uses: 78318
"\037\000\000\000\000\000\000\000" # Uses: 77630
"QP\025\025" # Uses: 74966
"\002\000\000\000" # Uses: 74181
"\377\377\377\377\377\377\377J" # Uses: 74179
"\000\000\000\000\000\000\000\000" # Uses: 71787
"\265CNP" # Uses: 71433
"9\001\000\000\000\000\000\000" # Uses: 69960
"MP\021|" # Uses: 69535
"\011\000\000\000\000\000\000\000" # Uses: 68410
"\\CNP" # Uses: 67927
"\000\000\000\002" # Uses: 67254
"\005\000\000\000\000\000\000\000" # Uses: 65293
"6\001\000\000\000\000\000\000" # Uses: 64476
"\376\002\000\000\000\000\000\000" # Uses: 64135
"OC\021P" # Uses: 64020
"\000\000\020P" # Uses: 63435
"\003\000\000\000\000\000\000\000" # Uses: 53609
"\325\000\000\000\000\000\000\000" # Uses: 52757
"\010\000\000\000\000\000\000\000" # Uses: 52478
"\030,CP" # Uses: 52071
"\023\000\000@" # Uses: 45491
"\015\006\000\000\000\000\000\000" # Uses: 45254
"\023\001\000\000\000\000\000\000" # Uses: 44333
"Y\002\000\000\000\000\000\000" # Uses: 44207
"\011\006\000\000\000\000\000\000" # Uses: 43173
"\000\000\000\000\000\000\000\004" # Uses: 42988
"\000\000\000\000\000\000\000\010" # Uses: 41990
"~\000\000\000\000\000\000\000" # Uses: 39981
"\315\002\000\000\000\000\000\000" # Uses: 38981
"\356\002\000\000\000\000\000\000" # Uses: 39170
"q\002\000\000\000\000\000\000" # Uses: 37363
"!\000\000\020" # Uses: 36295
"\375\002\000\000\000\000\000\000" # Uses: 36086
"'\001\000\000\000\000\000\000" # Uses: 34948
"\364\001\000\000\000\000\000\000" # Uses: 32888
"\313\002\000\000\000\000\000\000" # Uses: 31797
"\274\002\000\000\000\000\000\000" # Uses: 31571
"\355\002\000\000\000\000\000\000" # Uses: 25694
"\374\002\000\000\000\000\000\000" # Uses: 22963
"_\000\000\000\000\000\000\000" # Uses: 18193
"\352\000\000\000\000\000\000\000" # Uses: 14545
"Z\003\000\000\000\000\000\000" # Uses: 13280
"F\002\000\000\000\000\000\000" # Uses: 12882
"\362\002\000\000\000\000\000\000" # Uses: 12785
"\345\002\000\000\000\000\000\000" # Uses: 7550
"\001\001\000\000\000\000\000\000" # Uses: 166
###### End of recommended dictionary. ######
Done 42318302 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.lEzlvtR4ix corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.ZPD2i9sukE corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\242\000\000\000\000\000\000\000" # Uses: 4370
"\377\377\377\377\377\377\377I" # Uses: 4373
"\000\000\000\000\000\000\000\011" # Uses: 4191
"\001\000\000\000\000\000\000F" # Uses: 4145
"\377\377\377\377\377\377\377\037" # Uses: 4179
"Y\000\000\000\000\000\000\000" # Uses: 4206
"\376\377\377\377\377\377\377\377" # Uses: 4128
"\220\000\000\000\000\000\000\000" # Uses: 4200
"\307\001\000\000\000\000\000\000" # Uses: 4140
"\377\377\377\377\377\377\377?" # Uses: 4027
"\000\000\000\000\000\000\000|" # Uses: 4002
"\377\002" # Uses: 3968
"\000\000\000\000\000\000\000\017" # Uses: 3801
"\021\000\000\000\000\000\000\000" # Uses: 3886
";\000\000\000\000\000\000\000" # Uses: 3930
"\227\000\000\000\000\000\000\000" # Uses: 3889
"1\361\000\000\000\000\000\000" # Uses: 3786
"\376\377\377\377\377\377\377\007" # Uses: 3761
"\000\000\000\000\000\000\000\227" # Uses: 3771
"\037\001\000\000\000\000\000\000" # Uses: 3729
"\223\000\000\000\000\000\000\000" # Uses: 3760
"\377\377\377\377\377\377\003," # Uses: 3802
"\377\377\377\377\377\377\3779" # Uses: 3642
"9\000\000\000\000\000\000\000" # Uses: 3634
"\000\000\000\000\000\000\000\005" # Uses: 3625
"\000\000\000\000\000\000\000\033" # Uses: 3660
"\000\000\000\000\000\000\000\013" # Uses: 3578
"4\000\000\000\000\000\000\000" # Uses: 3573
"\000\000\000\000\000\000\000*" # Uses: 3550
"L\000\000\000\000\000\000\000" # Uses: 3493
"\000\000\000\000\000\000\0014" # Uses: 3527
"\001\000\000\000\000\000\000\011" # Uses: 3593
"\377\377\377\377\377\377\377\027" # Uses: 3344
"\001\000\000\000\000\000\000f" # Uses: 3388
"\000\000\000\000\000\000\000\007" # Uses: 3249
"\317\000\000\000\000\000\000\000" # Uses: 3246
"\377\377\377\377\377\377\377\014" # Uses: 3168
"/\000\000\000\000\000\000\000" # Uses: 3148
"\001\000\000\000\000\000\000\250" # Uses: 3161
"\335\000\000\000\000\000\000\000" # Uses: 3199
"\001\000\000\000\000\000\002\000" # Uses: 3056
"\001\000\000\000\000\000\000?" # Uses: 3040
"@\000\000\000\000\000\000\000" # Uses: 3121
"6\000\000\000\000\000\000\000" # Uses: 3070
"d\011\000\000\000\000\000\000" # Uses: 3006
"\003\000\000\000" # Uses: 2952
"\377\377\377\377\377\377\377\016" # Uses: 2947
"\000\000\000\000\000\000\000\015" # Uses: 2888
"\002\000\000\000" # Uses: 2609
"\375\000\000\000\000\000\000\000" # Uses: 2684
"\252\252\252\252\252\252\252*" # Uses: 2684
"\377\377\377\377\377\377\3772" # Uses: 2427
"\001\000\000\000\000\000\000\005" # Uses: 2400
"\001\000\000\000\000\000\000\202" # Uses: 2335
"M\000\000\000\000\000\000\000" # Uses: 2331
"\004\000" # Uses: 2300
"]\000\000\000\000\000\000\000" # Uses: 2103
"\377\377\377\377\377\377\377\013" # Uses: 2146
"\001\000\000\000\000\000\000l" # Uses: 1845
"\001\000\000\000\000\000\000[" # Uses: 1994
"+\000\000\000\000\000\000\000" # Uses: 1617
"\200\000\000\000\000\000\000\000" # Uses: 1620
"\377\007\000\000\000\000\000\000" # Uses: 1583
"\377\377\377\377\377\377\377\005" # Uses: 1570
"5\000\000\000\000\000\000\000" # Uses: 1540
"\000\000\000\000\000\000\0009" # Uses: 1454
"*\000\000\000\000\000\000\000" # Uses: 1485
"\007\000\000\000\000\000\000\000" # Uses: 1470
"\377\377\377\377\377\377\377+" # Uses: 1509
"\001\000\000\000\000\000\000R" # Uses: 1360
"\000\000\000\000\000\000\000," # Uses: 1139
"3\000\000\000\000\000\000\000" # Uses: 1113
"\000\000\000\000\000\000\000)" # Uses: 1089
"\377\017\000\000\000\000\000\000" # Uses: 1050
"\000\000\000\000\000\000\000\034" # Uses: 829
"\027\000\000\000\000\000\000\000" # Uses: 774
"k\000\000\000\000\000\000\000" # Uses: 716
"\377\377\377\377\377\377\377\006" # Uses: 387
###### End of recommended dictionary. ######
Done 12082569 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.ZPD2i9sukE corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.w1kuKJYl5e corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 122
```
"R\011\000\000\000\000\000\000" # Uses: 3797
"\330\001\000\000\000\000\000\000" # Uses: 3807
"\373\033%\270&qU\301\251\354\221B\205\005\2764,k\007\346" # Uses: 3826
"\001\000\000\000\000\000\012\215" # Uses: 3723
"\377\377\377\377\377\377\000\223" # Uses: 3821
"\377\377\377\377\377\377\000\236" # Uses: 3754
"\000\000\377\376" # Uses: 3702
"\000\000\000\000\000\000\002\014" # Uses: 3716
"\354\361\2552\275a3#\246\363\263\223D@\002\350\327\255\364\245" # Uses: 3604
"o\010\000\000" # Uses: 3736
"\001\000\000\000\000\000\015\017" # Uses: 3709
"\001\000\000\000\000\000\000\001" # Uses: 3691
"\001\000\000\000\000\000\001\333" # Uses: 3516
"\377\377\000\224" # Uses: 3615
"6\004\000\000\000\000\000\000" # Uses: 3619
"\020\000" # Uses: 3674
"\033\000\000@" # Uses: 3604
"g\010\000\000\000\000\000\000" # Uses: 3394
"\023\000\000\000\000\000\000\000" # Uses: 3605
"\000\012" # Uses: 3455
"\001\000\000\000\000\000\000\024" # Uses: 3499
"\377\377\377\377\377\377\000\200" # Uses: 3512
"\240\001" # Uses: 3326
"\007\000\000\000" # Uses: 3337
"r\271\276\212 X\245G\375\270h\371r\261\304\001l\002:P" # Uses: 3199
"5b\"\000\000\000\000\000" # Uses: 3277
"\025\000\000\000" # Uses: 3233
"\002\266" # Uses: 3146
"\200\001\000\000\000\000\000\000" # Uses: 3146
"\221\004\000\000\000\000\000\000" # Uses: 3274
"\000\000\000\000\000\000\000!" # Uses: 3179
"$\007" # Uses: 3155
"\000\000\000\000\000\000\001\254" # Uses: 3161
"\261\000\000\000\000\000\000\000" # Uses: 3184
"4\\\262\213\035\214\335l\277\365\365\314\364e!\350z\215\363\221" # Uses: 3041
"\212\002\000\000\000\000\000\000" # Uses: 3014
"\013\000" # Uses: 3082
"\002\255" # Uses: 2892
"D\233\034W1\306\351\231\011fR>I\303\367s\300$\031\012" # Uses: 2780
"U\377\377" # Uses: 2722
"\377\377\377\377\377\377\377\004" # Uses: 2601
"\037\000" # Uses: 2549
"U\035\021" # Uses: 2507
"\030\000" # Uses: 2547
"?\000\000\033" # Uses: 2411
"$\240\333\374&\2613\247\244(\320\261\254!*\310\004\213;\257" # Uses: 2358
"\224\001\000\000\000\000\000\000" # Uses: 2427
"\026\000\000\000\000\000\000\000" # Uses: 2370
"\012\000" # Uses: 2256
"\000\000\000\030" # Uses: 2264
"\027\000\000\000" # Uses: 2144
"\377\377\377\000" # Uses: 2070
"\000\000\000\000\000\000\000\274" # Uses: 2198
"\010p" # Uses: 1991
"\377\377\377\377\377\377\377\177" # Uses: 1950
"\007\001" # Uses: 1920
"\331\023\000\000\000\000\000\000" # Uses: 1840
"\000\000\000\006" # Uses: 1740
"\377\377\377\377\377\377\3776" # Uses: 1637
"\375\200\022\223\010\0336p\013\300a-$\300<\231\013\231(\305" # Uses: 1637
"\001\001\000\000\000\000\000\000" # Uses: 1640
"\000\000\000\000\000\000\001\274" # Uses: 1592
"\000\000\000\000\000\000\0010" # Uses: 1625
"\000\000\000\000\000\000\000D" # Uses: 1308
"\000\000\002\252" # Uses: 1389
"\370\377\377\377" # Uses: 1279
"\017\000\000\300" # Uses: 1178
"test interm\000\006iate ca" # Uses: 1068
"\377\377\377\013" # Uses: 898
"\377[" # Uses: 544
"\001\017" # Uses: 578
"0\015\006\011*\206H\206\001\013\015\001\005\367\000" # Uses: 561
"aSx\350\031\002\206\177yN\304I\337\036\322jr7G\210" # Uses: 452
"\326\012\000\000\000\000\000\000" # Uses: 296
"\377\377\377\377\377\377\377\017" # Uses: 158
"\001\000\001\224" # Uses: 141
"\000\000\000\027" # Uses: 40
"\227\001\000\000\000\000\000\000" # Uses: 51
###### End of recommended dictionary. ######
Done 15049092 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.w1kuKJYl5e corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.BeZhhwCgGJ corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"*\206H\206\367\015\001\011\017" # Uses: 27010
"U\035\023" # Uses: 27669
"K\003" # Uses: 27734
"\000\027" # Uses: 27762
"\001\000\000\000" # Uses: 27397
"\221?\000\300" # Uses: 27582
"\000\000\000\000\000\000\003\313" # Uses: 27249
"\377\377\377\377\377\377\377\004" # Uses: 27131
"\020\000\000 " # Uses: 27465
"\001\000\000\030" # Uses: 27765
"\000\000\000\200" # Uses: 27437
"U\035\033" # Uses: 27742
"\001\000\000\000\000\000\000\035" # Uses: 26807
"\377\377\377\377\377\377\377\000" # Uses: 26795
"U\035#" # Uses: 27442
"\026\000\000@" # Uses: 27407
"7\000\000\000\000\000\000\000" # Uses: 27223
"\001\000\000\000\000\000\000K" # Uses: 27331
"#\000\000\000\000\000\000\000" # Uses: 27045
"\004\000\000\000" # Uses: 27438
"U\035$" # Uses: 27457
"\177\000" # Uses: 27693
"\021\000\000 " # Uses: 27768
"\201\001\000\000\000\000\000\000" # Uses: 27079
"U\035." # Uses: 27497
"\000\000\000\227" # Uses: 27114
"\005\001\006" # Uses: 27619
"\001\000\000\020" # Uses: 27741
"<\000\000\000\000\000\000\000" # Uses: 26851
"\000\000\000\000\000\000\000T" # Uses: 26567
"U\343\037" # Uses: 27498
"\000\000\000\030" # Uses: 27247
"\377\377\377\377\377\377\377\034" # Uses: 26771
"A\000\000\033" # Uses: 26921
"6\000\000\000\000\000\000\000" # Uses: 26916
"\001\000\000\000\000\000\000\004" # Uses: 26785
"U\035\011" # Uses: 26835
"\207\010\255)\000\000\000\000" # Uses: 25881
"T\000\000\000\000\000\000\000" # Uses: 25921
"\036\000\000\000\000\000\000\000" # Uses: 26102
"-\000\000\000\000\000\000\000" # Uses: 25903
"\377\377\377\377\377\377\377\024" # Uses: 25950
"\002\000\000\000\000\000\000\000" # Uses: 25709
"U\035X" # Uses: 26272
"U\035\030" # Uses: 26224
"j\000\000\000\000\000\000\000" # Uses: 25717
"\005\000\000\000" # Uses: 26136
"\000\000\000\000\000\000\000\004" # Uses: 24431
"\001\001" # Uses: 24873
"\000\000\000\000\000\000\001\366" # Uses: 24388
"\000\000\000\000\000\000\000\002" # Uses: 24010
"?\000\000\004" # Uses: 24243
"=\004\000\000\000\000\000\000" # Uses: 23256
"\340\000\000\015" # Uses: 23394
"_\035\021" # Uses: 22933
" \000\000\035" # Uses: 22845
"\234\000\000\000" # Uses: 22598
"\377\377\377\177" # Uses: 22369
"\006\216" # Uses: 21169
"$\000\000\000\000\000\000\000" # Uses: 20780
"\000\000\000\000\000\000\000\035" # Uses: 20006
"Z\000\000\000\000\000\000\000" # Uses: 19566
"\006\011" # Uses: 19725
"\001\000\000\000\000\000\000/" # Uses: 19234
"\231\000\000\000\000\000\000\000" # Uses: 19066
"\376\377\377\376" # Uses: 19125
"\376\377\377\326" # Uses: 18802
"\000\000\000\000\000\000\004\245" # Uses: 18296
"\001\312" # Uses: 18362
"\003\000\000\000" # Uses: 17754
"\307\003" # Uses: 17545
"'\005\000\000\000\000\000\000" # Uses: 16556
"\025\000\000\000\000\000\000\000" # Uses: 16887
"\377\377\377\377\377\377\377\012" # Uses: 16394
"\001\000\000\004" # Uses: 16165
"*\000\000\000\000\000\000\000" # Uses: 14228
"\240\000\000\000" # Uses: 14278
"U\035\036" # Uses: 8485
###### End of recommended dictionary. ######
Done 37070411 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.BeZhhwCgGJ corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.9SmxJUgSqJ corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"\177\377\377\377\377\377\377\370" # Uses: 51081
"\377\377\377\377\377\377\377\002" # Uses: 51196
"\377\177" # Uses: 51485
"\377\377\377\377\377\377\377\377" # Uses: 51128
"\317\375" # Uses: 51482
"\023\000" # Uses: 51634
"\377\377\377\377\377\377\377\003" # Uses: 51396
"\375\320" # Uses: 51656
"\037\000" # Uses: 51538
"\004\000\000\000\000\000\000\000" # Uses: 51324
"\001\000\000\000" # Uses: 51572
"\001\007" # Uses: 51173
"\006\000\000\000" # Uses: 51541
"\317\375\000\000" # Uses: 51044
"\377\377\376\376" # Uses: 51089
"\377\377\377\377\377\377\377\307" # Uses: 50983
"\004U\000\000" # Uses: 51350
"@\000\000\032" # Uses: 51631
"\025\000" # Uses: 51332
"\000K" # Uses: 51490
"\001\000\000\000\000\000\000\\" # Uses: 51114
"\001\000\004\006" # Uses: 51240
"\200\000" # Uses: 51111
"\377\377\377\177" # Uses: 51567
"\000\200" # Uses: 51361
"\001\000\000\000\000\000\000\002" # Uses: 51775
"\000\000\375\320" # Uses: 50771
"\267\000\000\000\000\000\000\000" # Uses: 51470
"\001J" # Uses: 50884
"0\274\010\000\000\000\000\000" # Uses: 50968
"\377\377\377\377" # Uses: 50992
"\321\375\000\000" # Uses: 51219
"\003\000\000\000\000\000\000\000" # Uses: 51044
"\000\000\000\200" # Uses: 50816
"\001\000\000\000\000\000\000\020" # Uses: 51032
"\376\320" # Uses: 51187
"\021\000" # Uses: 51335
"\001\000\000\000\000\000\000L" # Uses: 50737
"\011\000\000\000\000\000\000\000" # Uses: 50860
"\202\000\000\000\000\000\000\000" # Uses: 50649
"\001\000\377\376" # Uses: 50899
"\321\375" # Uses: 51128
"\000\000\000\000\000\000\000\003" # Uses: 50836
"\376\377\377\377\377\377\377\377" # Uses: 50594
"A\000\000\000" # Uses: 50950
"\014\000\000\000\000\000\000\000" # Uses: 50503
"\000\000\000\000\000\000\000\011" # Uses: 50593
"\000\000\000\024" # Uses: 50531
"\377\377\377\377\377\001\000?" # Uses: 50263
"\002\000\000\000\000\000\000\000" # Uses: 50265
"\213\000\000\000\000\000\000\000" # Uses: 50538
"\320\375\000\000" # Uses: 50621
"\001\000\000d" # Uses: 50654
"\001\000\000\000\000\000\000\000" # Uses: 50076
"\000\000\000\032" # Uses: 49766
"\377\377\377\377\377\377\000\030" # Uses: 50151
"\021\000\000 " # Uses: 49480
"\200\000\000\000" # Uses: 50068
"\376\376" # Uses: 49676
"\001\000\000\0003\314>:" # Uses: 49134
"\377\017" # Uses: 49052
"\376\377\000\000" # Uses: 49318
"\301\000\000\007" # Uses: 49098
"\377\377\374\320" # Uses: 48981
"\001\000\000\000\000\000\000\011" # Uses: 48706
"\000\000\000 " # Uses: 48634
"\026\000" # Uses: 47635
"\017\000\000\000\000\000\000\000" # Uses: 47246
"\000\000\001=" # Uses: 46264
"\025\000\000\000" # Uses: 45496
"\000z" # Uses: 41208
"\037\000\000\000" # Uses: 40541
"\000\000\000\000\000\000\000&" # Uses: 37242
"\013\000\000\000\000\000\000\000" # Uses: 32491
"!\000\000\000" # Uses: 23549
"7H\3023\000\000\000\000" # Uses: 19511
"\000\026" # Uses: 17050
"\000\000\000\000\000\000\000\204" # Uses: 14734
###### End of recommended dictionary. ######
Done 44341408 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.9SmxJUgSqJ corpus/parse_name`
```

## parsed_certificate
command: cargo fuzz run -s none parsed_certificate /tmp/tmp.5ifFiWmjLq corpus/parsed_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\004" # Uses: 28334
"\002\000\000\000\000\000\000\000" # Uses: 28699
"\001\000\000\000\000\000\003\312" # Uses: 28444
"\031\000\000\300" # Uses: 28459
"U\035\017" # Uses: 28354
"\005\000\000\000\000\000\000\000" # Uses: 28437
"U\035\036" # Uses: 28559
"\377\377\377\377" # Uses: 28460
"\000\000\000\000\000\000\000\000" # Uses: 28351
"*\206H\206\367\015\001\011\017" # Uses: 28151
"U\035\037" # Uses: 28074
"+\006\001" # Uses: 28143
"o\005\000\000\000\000\000\000" # Uses: 28519
"U\035 " # Uses: 28445
"\000\000\000\000\000\000\005\020" # Uses: 28427
"\000\000\000\000\000\000\000\006" # Uses: 28200
"U\035!" # Uses: 28477
"U\035$" # Uses: 28305
"\000\000\000\000\000\000\015\320" # Uses: 28361
"\006\000\000\000" # Uses: 28644
"\377\377\377\377\376\377\377\377" # Uses: 28602
"+\006\001\005\005\007\001\001" # Uses: 28120
"\332\001" # Uses: 28113
"\020\000\000 " # Uses: 28227
"\001\000\000\000\000\000\002g" # Uses: 28294
"\001\237" # Uses: 28281
"\264\001\000\000\000\000\000\000" # Uses: 28284
"U\035%" # Uses: 28331
"U\035\022" # Uses: 28040
"\001\000\000\000\000\000\003\010" # Uses: 28267
"\021\000\000 " # Uses: 28143
"U\035\021" # Uses: 28311
"U\035\023" # Uses: 27902
"\377\377\377\177" # Uses: 28119
"\251\252\252\252\252\252\252\002" # Uses: 27946
"U\035\016" # Uses: 28894
"\004]" # Uses: 27985
"\001\036" # Uses: 27971
"\000\000" # Uses: 28051
"\013\000" # Uses: 27972
"*\203\010\214\234\036\001\002\002\001" # Uses: 27855
"\001\000\000\000\000\000\000\034" # Uses: 27732
"\001\000\000\000\000\000\000\023" # Uses: 27866
"\377\027" # Uses: 27594
"\201\000\000\006" # Uses: 27228
"\377\377" # Uses: 27360
"u\002\000\000\000\000\000\000" # Uses: 27370
"\024\000\000\000" # Uses: 27211
"\010\000\000\000\000\000\000\000" # Uses: 27472
"U\035\011" # Uses: 27376
"\027\000" # Uses: 27151
"\001\000\000\000\000\000\0035" # Uses: 26955
"\000\000\000\000" # Uses: 26972
"\000\012" # Uses: 26495
"\377\377\377\377\377\377\001\205" # Uses: 26390
"*\203\010tc\341\367\002\002\001" # Uses: 26375
"\200\000" # Uses: 26397
"\376\320" # Uses: 26621
"\025\000" # Uses: 26323
"\377\004" # Uses: 25910
"\377\377\377\377\377\377\377\377" # Uses: 25999
"\001\000\000\000" # Uses: 26009
"\377\377\377\377\377\377\377\012" # Uses: 25633
"!\000\000\020" # Uses: 24672
"\375\377\377\377" # Uses: 24210
"\000\027" # Uses: 23892
"U\035\006" # Uses: 22927
"\377\006" # Uses: 22520
"\000\002" # Uses: 22597
"*\203\010\214\233\033d\207\005\001" # Uses: 22158
"\000\004" # Uses: 21340
"\001\200" # Uses: 19926
"\001\000\000\000\000\000\000\002" # Uses: 19491
"\021\000\000\000" # Uses: 19293
"\001\000\000\000\000\000\000\001" # Uses: 18390
"\030\000\000\000\000\000\000\000" # Uses: 14106
"\006\000" # Uses: 4735
"\375\320" # Uses: 1203
###### End of recommended dictionary. ######
Done 26877056 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parsed_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parsed_certificate/ -max_total_time=120 /tmp/tmp.5ifFiWmjLq corpus/parsed_certificate`
```

