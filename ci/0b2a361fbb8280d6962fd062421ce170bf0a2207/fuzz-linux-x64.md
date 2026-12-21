# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 0b2a361fbb8280d6962fd062421ce170bf0a2207
run: https://github.com/NDevTK/APIClient/actions/runs/50911584982 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 18
```
  Downloaded current_platform v0.2.0
  Downloaded utf8parse v0.2.2
  Downloaded heck v0.5.0
  Downloaded anstream v1.0.0
  Downloaded cargo_metadata v0.23.1
  Downloaded libc v0.2.186
  Downloaded thiserror v2.0.18
  Downloaded quote v1.0.45
  Downloaded clap v4.6.1
  Downloaded rustc_version v0.4.1
  Downloaded colorchoice v1.0.5
  Downloaded semver v1.0.28
  Downloaded winnow v1.0.3
  Downloaded rayon-core v1.13.0
  Downloaded cargo-platform v0.3.3
  Downloaded unicode-ident v1.0.24
  Downloaded camino v1.2.2
  Downloaded serde_spanned v1.1.1
  Downloaded num_cpus v1.17.0
  Downloaded syn v2.0.117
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
   Compiling rayon-core v1.13.0
   Compiling camino v1.2.2
   Compiling anstyle v1.0.14
   Compiling rustix v1.1.4
   Compiling colorchoice v1.0.5
   Compiling anstyle-query v1.1.5
   Compiling getrandom v0.4.2
   Compiling thiserror v2.0.18
   Compiling serde v1.0.228
   Compiling serde_json v1.0.150
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling strsim v0.11.1
   Compiling clap_lex v1.1.0
   Compiling winnow v1.0.3
   Compiling heck v0.5.0
   Compiling memchr v2.8.0
   Compiling bitflags v2.11.1
   Compiling itoa v1.0.18
   Compiling current_platform v0.2.0
   Compiling anyhow v1.0.102
   Compiling cfg-if v1.0.4
   Compiling linux-raw-sys v0.12.1
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling clap_builder v4.6.0
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling either v1.16.0
   Compiling fastrand v2.4.1
   Compiling rayon v1.12.0
   Compiling tempfile v3.27.0
   Compiling clap v4.6.1
   Compiling toml v1.1.2+spec-1.1.0
   Compiling cargo_metadata v0.23.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 17.66s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.mlc402GBpl corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 199
```
"\001\000\000\000\000\000\000\030" # Uses: 361
"5\000\000\000\000\000\000\000" # Uses: 315
"\010\000\000\000" # Uses: 346
"\377\377\377\377\377\377\377\032" # Uses: 331
"\367\377\377\377\377\377\377\377" # Uses: 333
"\001\000\000\000\000\000\000\024" # Uses: 328
"\000\000\000\010" # Uses: 308
"\377\377\377\377\377\377\377\010" # Uses: 348
"\376\377\377\377\377\377\377\377" # Uses: 336
"\001\000\000\017" # Uses: 313
"z\000\000\000\000\000\000\000" # Uses: 352
"\377\377\377\377\377\377\000\270" # Uses: 309
"\001\323" # Uses: 362
"\003\000\000\000\000\000\000\000" # Uses: 340
"\000\022" # Uses: 325
"\001V" # Uses: 324
"\002\000\000\000\000\000\000\000" # Uses: 313
"=\000\000\000\000\000\000\000" # Uses: 276
"\377\377\001\320" # Uses: 337
"\001\000\000\000\000\000\000\007" # Uses: 290
"\022\000" # Uses: 302
",\001\000\000\000\000\000\000" # Uses: 294
"\312\000" # Uses: 279
"\012\000" # Uses: 272
"\000\000\000\000\000\000\000\002" # Uses: 271
"\005\000" # Uses: 287
"\357\377\377\377" # Uses: 280
"\026\000\000\000\000\000\000\000" # Uses: 265
"\000\002" # Uses: 241
"\027\000\000\000" # Uses: 242
"\374\000\000\000" # Uses: 248
"\001\002" # Uses: 215
"\001\000\000\000\000\000\000\006" # Uses: 215
"\001\012" # Uses: 206
"\001\000\000\000\000\000\000\001" # Uses: 228
"\001\000\000\000\000\000\000\366" # Uses: 223
"\007\000\000\000\000\000\000\000" # Uses: 201
"1\000\000\000\000\000\000\000" # Uses: 207
"\001\000\000\370" # Uses: 167
"\307%\001\000\000\000\000\000" # Uses: 172
"\377\007" # Uses: 163
"\377\012" # Uses: 176
"[\010" # Uses: 175
"\247\000\000\000\000\000\000\000" # Uses: 161
"\032\000\000\000" # Uses: 153
"\377\377\377\310" # Uses: 159
"\000\000\000\002" # Uses: 160
"\001\000\000\000\000\000\000&" # Uses: 129
"\001\000\000\000\000\000\001m" # Uses: 134
"\000\000\000\000\000\000\000\261" # Uses: 161
"\001\261" # Uses: 135
"\001\033" # Uses: 126
"\320\002" # Uses: 113
"d\000\000\000" # Uses: 92
")\000\000\000\000\000\000\000" # Uses: 92
"\000\000\001\007" # Uses: 85
"\034\000\000\000" # Uses: 86
"9\000\000\000" # Uses: 79
"\000\000\003\233" # Uses: 70
"\000\000\000\357" # Uses: 66
"\001\000\000\000\000\000\000S" # Uses: 53
"\001\000\000\000\000\000\000{" # Uses: 73
"\013\000\000\000" # Uses: 67
"\014\001" # Uses: 58
"\015\014\000\000\000\000\000\000" # Uses: 63
"\017\000" # Uses: 57
"\000\000\000\000\000\000\000\353" # Uses: 51
"\376\377\377\377\377\377\377\017" # Uses: 40
"\377\023" # Uses: 44
"\377\377" # Uses: 43
"\000\000\000\000\000\000\014\014" # Uses: 39
"\001\000\000\025" # Uses: 24
"\037\000\000\000" # Uses: 14
"\001\000\000\021" # Uses: 16
"f\000\000\000\000\000\000\000" # Uses: 17
"\000\000\000\004" # Uses: 9
"\377\377\003\000" # Uses: 6
"\000\000\000\006" # Uses: 4
###### End of recommended dictionary. ######
Done 616168 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.mlc402GBpl corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.yldDVsxMJU corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"Q\035\017" # Uses: 2185
"\344\007\000\000\000\000\000\000" # Uses: 2145
"\325\377\377\377" # Uses: 2118
"q\255\012\000\000\000\000\000" # Uses: 2215
"\010\000\000\000\000\000\000\000" # Uses: 2206
" \000\000\013" # Uses: 2184
"\027\000\000\000" # Uses: 2136
"\004\000" # Uses: 2260
"\000\010" # Uses: 2236
"\026\000\000\000\000\000\000\000" # Uses: 2180
"\033\000\000\000" # Uses: 2236
"0\015\206\006*H\011\206\367\015\001\001\013\005\000" # Uses: 2163
"\023\000\000\000" # Uses: 2141
"\012\001" # Uses: 2135
"\376\377\377\377\377\377\377\177" # Uses: 2164
"\013\000\000\000\000\000\000\000" # Uses: 2173
"0\015\006\011*\206\310\206\367\015\001\001\013\005\000" # Uses: 2138
"\025\000\000\000\000\000\000\000" # Uses: 2040
"L\035#" # Uses: 2070
"\377\377\377\012" # Uses: 1963
"\000\012" # Uses: 2061
"U\035\010" # Uses: 1935
"\001\000\000\000\000\000\000\035" # Uses: 1973
"\021\000" # Uses: 1972
"\021\000\000 " # Uses: 1925
" \000\000\020" # Uses: 1911
"\"\000\000\000\000\000\000\000" # Uses: 1901
"\374\377\377\377" # Uses: 1910
"\001\000\000\015" # Uses: 1879
"\005\000" # Uses: 1803
"\006\000" # Uses: 1778
"\005\000\000\000" # Uses: 1852
"\017\000\000 " # Uses: 1760
"\201\000" # Uses: 1827
"\376\377\377\377" # Uses: 1759
"_\000\000\000\000\000\000\000" # Uses: 1787
"\000\000\000\000\000\000\006\003" # Uses: 1726
"\341\001\000\000\000\000\000\000" # Uses: 1643
"\376\377\377\370" # Uses: 1631
"\377\005" # Uses: 1602
"\377\377" # Uses: 1635
"\020\000\000\000" # Uses: 1514
"\030\000\000\000\000\000\000\000" # Uses: 1534
"\364\377\377\377" # Uses: 1476
"\377\377\377\377\377\377\377\020" # Uses: 1462
"\000\000\000\364" # Uses: 1470
"\000\024" # Uses: 1418
"\007\000\000\000" # Uses: 1225
"\377\377\377\013" # Uses: 1275
"\001\000\000\014" # Uses: 1291
")\000\000\000" # Uses: 1149
"\000\000\000\000\000\000\002%" # Uses: 1128
"1\0250\023\006\003U\004\003\014\014interm" # Uses: 1139
"0\015\006H\367\011*\206\206\015\001\001\013\005\000" # Uses: 1062
"\000\000\000\000\000\000\000\005" # Uses: 1084
"\200\377\377\377\377\377\377\377" # Uses: 1097
"\000\000\000\004" # Uses: 915
"\027\000\000\000\000\000\000\000" # Uses: 851
"(\000\000\000" # Uses: 878
"\024\000\000\000\000\000\000\000" # Uses: 800
"\006\377\377\377\377\377\377\377" # Uses: 735
"u\011\000\000\000\000\000\000" # Uses: 718
"0\202\003\2000\202\002h\240\003\002\001\002\002\02415\177r\000N\030\365\201\0033\316T<H\213\246}\240\2140\015\006\011*\206H\206\367\015\001\001\013\005\0000\0171\0150\013\006\003U\004\003\014\004R" # Uses: 680
"\257\233:p\206E\010\255\002\315\374\375FH\202}Fc1\333" # Uses: 652
"\023\000" # Uses: 593
"\001\000\000\000\000\000\003\240" # Uses: 499
"\377\177" # Uses: 443
"U\025\016" # Uses: 414
"1\0170\015\006\003U\004\003\014\006targ" # Uses: 412
"\001\000\000\000\000\000\000\010" # Uses: 398
"\001\000\000\001" # Uses: 384
"\001\000\000\000\000\000\000\036" # Uses: 320
"\236\003\000\000\000\000\000\000" # Uses: 279
"\377\377\000\012" # Uses: 242
"\000\000\000\000\000\001\002p" # Uses: 221
"\001\000\000\000\000\000\001\023" # Uses: 221
"\001\024" # Uses: 126
"\000\000\000\000\000\000\001\024" # Uses: 99
###### End of recommended dictionary. ######
Done 4360866 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.yldDVsxMJU corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.Q9GJVdljXC corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#49581354	REDUCE cov: 454 ft: 845 corp: 227/9872b lim: 4096 exec/s: 652386 rss: 43Mb L: 10/133 MS: 5 ChangeBinInt-ChangeByte-EraseBytes-ChangeBinInt-ChangeBinInt-
#49896406	REDUCE cov: 454 ft: 845 corp: 227/9856b lim: 4096 exec/s: 656531 rss: 43Mb L: 79/133 MS: 2 ChangeBit-EraseBytes-
#50288656	REDUCE cov: 454 ft: 845 corp: 227/9855b lim: 4096 exec/s: 653099 rss: 43Mb L: 20/133 MS: 5 EraseBytes-ChangeByte-CMP-ChangeBinInt-CrossOver- DE: " \000\000\020"-
#51019080	REDUCE cov: 454 ft: 845 corp: 227/9847b lim: 4096 exec/s: 654090 rss: 43Mb L: 87/133 MS: 4 ChangeBit-InsertByte-ChangeASCIIInt-EraseBytes-
#51733032	REDUCE cov: 454 ft: 845 corp: 227/9846b lim: 4096 exec/s: 654848 rss: 43Mb L: 19/133 MS: 2 ChangeBit-EraseBytes-
#52820586	REDUCE cov: 454 ft: 845 corp: 227/9845b lim: 4096 exec/s: 652106 rss: 43Mb L: 19/133 MS: 4 EraseBytes-ChangeBit-CrossOver-CopyPart-
#52822592	REDUCE cov: 454 ft: 845 corp: 227/9841b lim: 4096 exec/s: 652130 rss: 43Mb L: 15/133 MS: 1 EraseBytes-
#53424559	REDUCE cov: 454 ft: 845 corp: 227/9834b lim: 4096 exec/s: 651519 rss: 43Mb L: 12/133 MS: 2 EraseBytes-CrossOver-
#53695595	REDUCE cov: 454 ft: 845 corp: 227/9832b lim: 4096 exec/s: 646934 rss: 43Mb L: 10/133 MS: 1 EraseBytes-
#53736067	REDUCE cov: 454 ft: 845 corp: 227/9829b lim: 4096 exec/s: 647422 rss: 43Mb L: 92/133 MS: 2 EraseBytes-ChangeBinInt-
#53761894	REDUCE cov: 454 ft: 845 corp: 227/9828b lim: 4096 exec/s: 647733 rss: 43Mb L: 9/133 MS: 2 ChangeBit-EraseBytes-
#53921105	REDUCE cov: 454 ft: 845 corp: 227/9826b lim: 4096 exec/s: 649651 rss: 43Mb L: 7/133 MS: 1 EraseBytes-
#53958444	REDUCE cov: 454 ft: 845 corp: 227/9825b lim: 4096 exec/s: 650101 rss: 43Mb L: 6/133 MS: 4 CrossOver-InsertByte-ChangeASCIIInt-EraseBytes-
#55187681	REDUCE cov: 454 ft: 845 corp: 227/9823b lim: 4096 exec/s: 649266 rss: 43Mb L: 8/133 MS: 2 ChangeBit-EraseBytes-
#62155240	REDUCE cov: 454 ft: 845 corp: 227/9822b lim: 4096 exec/s: 647450 rss: 43Mb L: 5/133 MS: 4 EraseBytes-CMP-ShuffleBytes-ChangeBit- DE: "*\003"-
#62226510	REDUCE cov: 454 ft: 845 corp: 227/9821b lim: 4096 exec/s: 648192 rss: 43Mb L: 5/133 MS: 5 ChangeBinInt-ChangeByte-EraseBytes-ChangeBit-CMP- DE: "*\203"-
#63976978	REDUCE cov: 454 ft: 845 corp: 227/9819b lim: 4096 exec/s: 646232 rss: 43Mb L: 13/133 MS: 3 EraseBytes-ChangeBit-ChangeBinInt-
#67108864	pulse  cov: 454 ft: 845 corp: 227/9819b lim: 4096 exec/s: 645277 rss: 43Mb
#68612148	REDUCE cov: 454 ft: 845 corp: 227/9811b lim: 4096 exec/s: 647284 rss: 43Mb L: 87/133 MS: 5 ChangeBit-EraseBytes-CopyPart-CrossOver-InsertByte-
#69966737	REDUCE cov: 454 ft: 845 corp: 227/9803b lim: 4096 exec/s: 647840 rss: 43Mb L: 24/133 MS: 4 ChangeBinInt-EraseBytes-ChangeASCIIInt-ChangeBit-
#70151424	REDUCE cov: 454 ft: 845 corp: 227/9802b lim: 4096 exec/s: 643591 rss: 43Mb L: 5/133 MS: 2 PersAutoDict-EraseBytes- DE: "\002\004"-
#71137988	REDUCE cov: 454 ft: 845 corp: 227/9798b lim: 4096 exec/s: 646708 rss: 43Mb L: 83/133 MS: 4 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-ChangeBit-
#71745711	REDUCE cov: 454 ft: 845 corp: 227/9782b lim: 4096 exec/s: 646357 rss: 43Mb L: 79/133 MS: 3 EraseBytes-CopyPart-CrossOver-
#71789307	REDUCE cov: 454 ft: 845 corp: 227/9744b lim: 4096 exec/s: 646750 rss: 43Mb L: 41/133 MS: 1 EraseBytes-
#72168354	REDUCE cov: 454 ft: 845 corp: 227/9729b lim: 4096 exec/s: 644360 rss: 43Mb L: 81/133 MS: 2 ChangeBit-EraseBytes-
#72831111	REDUCE cov: 454 ft: 845 corp: 227/9728b lim: 4096 exec/s: 644523 rss: 43Mb L: 21/133 MS: 2 EraseBytes-ShuffleBytes-
#72944277	REDUCE cov: 454 ft: 845 corp: 227/9727b lim: 4096 exec/s: 645524 rss: 43Mb L: 20/133 MS: 1 EraseBytes-
#73662929	REDUCE cov: 454 ft: 845 corp: 227/9726b lim: 4096 exec/s: 646166 rss: 43Mb L: 10/133 MS: 2 ChangeBinInt-EraseBytes-
#75398421	REDUCE cov: 454 ft: 845 corp: 227/9724b lim: 4096 exec/s: 644430 rss: 43Mb L: 22/133 MS: 2 EraseBytes-ChangeBit-
#77552761	DONE   cov: 454 ft: 845 corp: 227/9724b lim: 4096 exec/s: 640931 rss: 43Mb
###### Recommended dictionary. ######
"@\000\000\000\000\000\000\000" # Uses: 146941
"*\004" # Uses: 155585
"\000\000\000\000" # Uses: 154166
"\377\377\377\377\377\377\3778" # Uses: 146855
"\001\000\000\000\000\000\000_" # Uses: 146395
"\001\000\000\002" # Uses: 154389
"\377\377\377\377" # Uses: 154707
"\002\004" # Uses: 155929
"\377\377\377\377\377\377\377\377" # Uses: 146662
"\007\000\000 " # Uses: 154368
"\000\000\000\000\000\000\0001" # Uses: 146510
"\002\000\000\000\000\000\000\000" # Uses: 146592
"!\000\000\025" # Uses: 154007
" \000\000\020" # Uses: 154101
"\201\000\000\001" # Uses: 154903
"\000\000\000\000\000\000\000\012" # Uses: 147346
"\217?\000\340" # Uses: 154954
"\377\377\377\377\377\377\377\013" # Uses: 146705
"*\005" # Uses: 155619
"\020\000" # Uses: 156520
"*?" # Uses: 155907
"r\000\000\000\000\000\000\000" # Uses: 146527
"*\003" # Uses: 155283
"j\003" # Uses: 156268
"\301\000\000)" # Uses: 154006
"\001\005" # Uses: 156272
"\001\000\000\000\000\000\000\000" # Uses: 146948
"**" # Uses: 155848
"\021\000" # Uses: 156287
"+\004" # Uses: 155177
"\037\000\000\013" # Uses: 153808
"\006\000" # Uses: 154789
"\000\004" # Uses: 155349
"\000\000\000\000\000\000\000\000" # Uses: 141874
"*\006" # Uses: 149149
"&\004" # Uses: 147051
"2\003" # Uses: 144893
"*~" # Uses: 143443
"`\000\000\011" # Uses: 141643
"\001\000\000\000\000\000\000\002" # Uses: 124540
"\000\000\000\000\000\000\000|" # Uses: 120011
"2\000\000\000\000\000\000\000" # Uses: 118092
"*0" # Uses: 114687
"\377\377\377\377\377\377\3771" # Uses: 108506
"\000\000\000\000\000\000\000," # Uses: 94133
"\013\000" # Uses: 85724
"*\203" # Uses: 28480
###### End of recommended dictionary. ######
Done 77552761 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.Q9GJVdljXC corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.LqXiPYehkT corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\012\000\000\300" # Uses: 7117
"\367\377\377\377\377\377\377\177" # Uses: 7301
"\020\000\000\000\000\000\000\000" # Uses: 7165
"\001\000\000\200" # Uses: 7278
"\201\000" # Uses: 7135
"\000\000\000\000\000\000\000\351" # Uses: 7148
"\353\001" # Uses: 7178
"\003\000\000\200" # Uses: 7052
"\010\000" # Uses: 7104
"\001\200" # Uses: 7067
"?\000\000\032" # Uses: 6948
"\376\377\377\377\377\377\377\377" # Uses: 6786
"\316\000\000\000" # Uses: 6940
"\001\005" # Uses: 6908
"E\001\000\000" # Uses: 6903
"\351\000\000\000\000\000\000\000" # Uses: 6913
"U\035\023" # Uses: 6705
"U\035%" # Uses: 6796
"\006\000\000\200" # Uses: 6704
"\377\377\3770" # Uses: 6661
"\177\000\000\010" # Uses: 6639
"\001\000\000\003" # Uses: 6679
"U\035\021" # Uses: 6590
"\377\377\000\275" # Uses: 6659
"A\000\000\024" # Uses: 6526
"\201!\000\000\000\000\000\000" # Uses: 6474
"\377\377\377\377\377\377\377\222" # Uses: 6375
"\001\000\000\000\000\000\000S" # Uses: 6343
"\001\000\000\373" # Uses: 6484
"\377\377\377\377\377\377r\316" # Uses: 6120
"\001\373" # Uses: 6082
"\021\000\000 " # Uses: 6126
"\222\000\000\000\000\000\000\000" # Uses: 5966
"\001\000\000\000\000\000\000\002" # Uses: 6132
"\000\000\000\000\000\000\000i" # Uses: 5904
"\000\000\000\000\000\000\000\015" # Uses: 5873
"\377\377" # Uses: 5609
"1\0350\033\006\003U\004\003\014\024test \377\236termediate ca" # Uses: 5583
"\315z\000\000\000\000\000\000" # Uses: 5502
"\000\000\000\000\000\000\000a" # Uses: 5414
"\376\377\377\357" # Uses: 4953
"\310\007\000\000\000\000\000\000" # Uses: 4887
"\377\002" # Uses: 4615
"\001\000\000\000\000\000\001\026" # Uses: 4736
"\002\000\000\200" # Uses: 4614
"+\006\001\005\005\007\001" # Uses: 4602
"\376\376" # Uses: 4480
"\177\001\000\000\000\000\000\000" # Uses: 4379
"\352\377\377\377" # Uses: 4400
"d\000\000\000\000\000\000\000" # Uses: 4296
"@\000\000\024" # Uses: 4240
"\347\000\000\000" # Uses: 4194
"\001\000\0004" # Uses: 4093
"\002UUUUUUU" # Uses: 4356
"\034\000\000\300" # Uses: 4242
"\266\031\000\000\000\000\000\000" # Uses: 3526
"@\000\000\000\000\000\000\000" # Uses: 3458
"\377\376" # Uses: 3367
"\003\000\000\000" # Uses: 3080
"\001\000\000\000\000\000\000\001" # Uses: 2951
"\377\377\377\377\377\377\377\221" # Uses: 2857
"\377\377\377\377\377\377\377\023" # Uses: 2902
"\360\001\000\000\000\000\000\000" # Uses: 2754
"\000\000\000\036" # Uses: 2795
"\005\000\000\200" # Uses: 2601
"\356\377\377\377" # Uses: 2556
"\001\000\000\000\000\000\000\035" # Uses: 2400
"\275\001\000\000" # Uses: 2481
"\377\377\377\377\377\377\000\340" # Uses: 2061
"\200\000\000\001" # Uses: 1849
"\377\377\377\377\377\377\377\036" # Uses: 1560
"\001\000\000\000\000\000\000\020" # Uses: 1549
"\001\000\000\036" # Uses: 1256
"1\0350\033\006\003U\004\003\014\024test\002\000\000\000\000\000\000\000diat` ca" # Uses: 1129
"T\035\017" # Uses: 1002
"1\0350\033\006\003U\004\003\014\024test intermediat\226 ca" # Uses: 851
"1\0350\033\006\003U\004\003\014\024test i\000\000\000\000\000\000\000\001\000\000\000\000\000a" # Uses: 614
"\232\225\027\000\000\000\000\000" # Uses: 464
###### End of recommended dictionary. ######
Done 11074298 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.LqXiPYehkT corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.eBMn0YioT4 corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000" # Uses: 10060
"\000\005" # Uses: 10039
"\377\377\377\377\377\377\377\265" # Uses: 10059
"\017\000\000\000\000\000\000\000" # Uses: 10096
"\001\000\000\000\000\000\000\023" # Uses: 10034
"\033\000" # Uses: 9902
"Content" # Uses: 10016
"NumPire" # Uses: 9685
"\000\000\000I" # Uses: 9819
"LimitedSubje" # Uses: 9695
"NumPare" # Uses: 9633
"\005\000" # Uses: 9678
"Nuquenc" # Uses: 9420
"l\000\000\000\000\000\000\000" # Uses: 9439
"\0002" # Uses: 9533
"\334\000\000\000\000\000\000\000" # Uses: 9271
"\001\000\000\000\000\000\000N" # Uses: 9312
"BlockedSPKIs" # Uses: 9266
"\000\004" # Uses: 9279
"\005\000\000\000" # Uses: 9117
"J\000\000\000\000\000\000\000" # Uses: 9146
"Sequenc" # Uses: 9193
"Seque$Znce" # Uses: 8993
"\012\000\000\000" # Uses: 9036
"ContentType" # Uses: 8987
"\015\000" # Uses: 8571
"\341\000\000\000\000\000\000\000" # Uses: 8631
"n\001\000\000\000\000\000\000" # Uses: 8690
"\377\015" # Uses: 8741
"6\316u\355\352\200o\011\205\024V\203)NT\333\337\360/\310!\207\014\365\006z0\215\025\004\276:" # Uses: 8534
"\377\030" # Uses: 8470
"Bl\177ckedSPKI" # Uses: 8457
"Nu6666666666666" # Uses: 7915
"\367\377\377\377" # Uses: 8178
"\377\377\003L" # Uses: 7888
"/\000\000\000\000\000\000\000" # Uses: 7818
"\376\377\377\377\377\377\377\003" # Uses: 7852
"8\000\000\000\000\000\000\000" # Uses: 7815
"\001\000\000\000\000\000\000\344" # Uses: 7655
"BlockedSPKI" # Uses: 7730
"%\000\000\000\000\000\000\000" # Uses: 7346
"\377\377\377\377\377\377\377\000" # Uses: 7462
"\000\020" # Uses: 7174
"\037\000\000\000\000\000\000\000" # Uses: 6952
"\377\377\377j" # Uses: 6898
"\377\377\377\377\377\377\377\003" # Uses: 6835
"\000\000\000\000\177\377\377\377" # Uses: 6768
"\001\000\000\000\000\000\000\204" # Uses: 6309
"\017\000" # Uses: 6287
"\000\000\000\000\000\000\000M" # Uses: 6033
"\006\000\000\000\000\000\000\000" # Uses: 5846
"_\000\000\000\000\000\000\000" # Uses: 5794
"\001\000\000I" # Uses: 5709
"\011\000" # Uses: 5604
"\001\000\000\020" # Uses: 5516
"\000\000\0008" # Uses: 5310
"\373\377\377\377" # Uses: 5135
"\023\000" # Uses: 5246
"\013\000" # Uses: 5148
"qSeuencKIs" # Uses: 4603
"1\000\000\000\000\000\000\000" # Uses: 4468
"\261?\242\346\023\032\210\212\001\363\326 V\373\016\373\351\231\353kn\024\222v\023\340+\250\270\373\004n" # Uses: 4425
"\214\000\000\000\000\000\000\000" # Uses: 4120
"9\000\000\000\000\000\000\000" # Uses: 3993
"Seenn" # Uses: 3970
"\377\377\377\372" # Uses: 3709
"\001\014" # Uses: 3798
"\377\377\377\357" # Uses: 3621
"\377\377\377\005" # Uses: 3506
"\001\031" # Uses: 3520
"\377\377\377\377\377\377\377\301" # Uses: 2604
"\001\000\000\000\000\000\000\030" # Uses: 1847
"\001\000\000\000\000\000\000\005" # Uses: 1134
"\000\000\000\373" # Uses: 1056
"\001\000\000\000\000\000\000]" # Uses: 1069
"\357U\022\204qR2\336\222\342F\303#2\223b\2612I;\261kX\236GuR\013\353\207\032V" # Uses: 1026
"\000\000\000\374" # Uses: 570
"\376\377\377\373" # Uses: 371
###### End of recommended dictionary. ######
Done 21922225 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.eBMn0YioT4 corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.ChdzrLS4Ut corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\003\000\000\000\000\000\000\000" # Uses: 2866
"&\000\000\000\000\000\000\000" # Uses: 2882
"\001\000\000\000\000\000\000\004" # Uses: 2849
"\013\000" # Uses: 2872
":\000\000\000\000\000\000\000" # Uses: 2918
"\361\375\000\000" # Uses: 2855
"1\000\000\000\000\000\000\000" # Uses: 2836
"\000\000\000\000\000\000\000\026" # Uses: 2714
"\377\377\377\377\377\377\377\017" # Uses: 2701
"\001\000\000\000\000\000\000 " # Uses: 2690
"\0121" # Uses: 2693
"v\000\000\000\000\000\000\000" # Uses: 2623
",\017\000\000" # Uses: 2661
"\000\000\000\000\000\000\000\012" # Uses: 2673
"23" # Uses: 2712
"\377\177" # Uses: 2573
"\000\000\000\000\000\000\000\004" # Uses: 2596
"\017\000\000\000\000\000\000\000" # Uses: 2549
"\000\000\0144" # Uses: 2620
"\277\000\000\177" # Uses: 2581
"p\000\000\000\000\000\000\000" # Uses: 2461
"\377\377\377\177" # Uses: 2528
"\377\377\377\377\377\377\377\014" # Uses: 2431
"6\000\000\000\000\000\000\000" # Uses: 2389
"\240\002" # Uses: 2414
"\000\003" # Uses: 2418
"\001\000\000\000\000\000\000%" # Uses: 2338
"\000\000\000\000\000\000\000\020" # Uses: 2207
"?\000\000\000\000\000\000\000" # Uses: 2220
";3&\007" # Uses: 2225
"\001\000\000\000\000\000\000\012" # Uses: 2196
"\012\000\000\000\000\000\000\000" # Uses: 2050
"\377\377\342\376" # Uses: 2170
"\321\375" # Uses: 2091
"\000\000" # Uses: 1945
"\311\317\000\000" # Uses: 1893
"\007\000" # Uses: 1962
"28" # Uses: 1981
"\326\343" # Uses: 1968
"\000\000\375\360" # Uses: 1814
"46" # Uses: 1695
"%8" # Uses: 1639
"\000\000\010\000" # Uses: 1693
"\005\000\000\000" # Uses: 1541
"\377\377\000\235" # Uses: 1559
"\377\377/|" # Uses: 1534
"\321\375\000\000" # Uses: 1550
"08\000\000" # Uses: 1443
"\001\000\000\000\000\000\000\034" # Uses: 1494
"||||" # Uses: 1342
"\000\000\000\000\000\000\000\002" # Uses: 1402
"\357\375\000\000" # Uses: 1347
"66" # Uses: 1387
"\377\376" # Uses: 1259
"\021\000\000\300" # Uses: 1317
"1\021" # Uses: 1227
"\001\00049" # Uses: 1194
"\001\000\000\000\000\000\000\003" # Uses: 1107
"\031\000\000\000\000\000\000\000" # Uses: 1139
"\377\377\374\320" # Uses: 967
"\001\000\000\000\000\000\0074" # Uses: 854
"3`\000\000" # Uses: 838
"\213\377\037\300" # Uses: 813
"\001\000\375\320" # Uses: 755
"\000\000\000\000\000\000\000\014" # Uses: 740
"\020\000\000\000\000\000\000\000" # Uses: 669
"\001\020" # Uses: 676
"\001\000\000\200" # Uses: 631
"\320\375\000\000" # Uses: 548
"\001\000\001\003" # Uses: 538
"#$" # Uses: 456
"34\000\000" # Uses: 393
"\001\000\000\010" # Uses: 353
"\000\000\222\377" # Uses: 303
"\377\37714" # Uses: 244
"<===" # Uses: 180
"\031\000" # Uses: 117
"\377\377/\006" # Uses: 102
###### End of recommended dictionary. ######
Done 5460993 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.ChdzrLS4Ut corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.G1uogCz9R2 corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 120
```
#2599542	REDUCE cov: 2129 ft: 14436 corp: 3634/619Kb lim: 1076 exec/s: 22030 rss: 42Mb L: 14/1033 MS: 2 ChangeASCIIInt-EraseBytes-
#2599919	REDUCE cov: 2129 ft: 14436 corp: 3634/619Kb lim: 1076 exec/s: 22033 rss: 42Mb L: 5/1033 MS: 2 ChangeByte-EraseBytes-
#2600310	NEW    cov: 2129 ft: 14437 corp: 3635/620Kb lim: 1076 exec/s: 22036 rss: 42Mb L: 949/1033 MS: 1 PersAutoDict- DE: "::\001\000\000\000\000\000\000"-
#2600376	NEW    cov: 2129 ft: 14438 corp: 3636/621Kb lim: 1076 exec/s: 22037 rss: 42Mb L: 939/1033 MS: 1 ChangeByte-
#2600382	NEW    cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22037 rss: 42Mb L: 939/1033 MS: 1 ChangeByte-
#2600499	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22038 rss: 42Mb L: 16/1033 MS: 2 CrossOver-EraseBytes-
#2600825	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22040 rss: 42Mb L: 23/1033 MS: 1 EraseBytes-
#2600917	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22041 rss: 42Mb L: 89/1033 MS: 2 CMP-EraseBytes- DE: "\0012"-
#2600986	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22042 rss: 42Mb L: 107/1033 MS: 4 PersAutoDict-EraseBytes-ChangeByte-EraseBytes- DE: "127.0.0"-
#2601043	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22042 rss: 42Mb L: 821/1033 MS: 2 ChangeByte-EraseBytes-
#2601234	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22044 rss: 42Mb L: 76/1033 MS: 1 EraseBytes-
#2601910	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22050 rss: 42Mb L: 50/1033 MS: 1 EraseBytes-
#2602016	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22050 rss: 42Mb L: 73/1033 MS: 1 EraseBytes-
#2602032	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22051 rss: 42Mb L: 484/1033 MS: 1 EraseBytes-
#2602343	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22053 rss: 42Mb L: 8/1033 MS: 1 EraseBytes-
#2602715	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22056 rss: 42Mb L: 213/1033 MS: 2 CopyPart-EraseBytes-
#2602731	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22057 rss: 42Mb L: 120/1033 MS: 1 EraseBytes-
#2603018	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22059 rss: 42Mb L: 297/1033 MS: 2 InsertByte-EraseBytes-
#2603059	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22059 rss: 42Mb L: 14/1033 MS: 1 EraseBytes-
#2603294	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22061 rss: 42Mb L: 29/1033 MS: 5 CopyPart-InsertByte-InsertByte-ShuffleBytes-EraseBytes-
#2603300	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22061 rss: 42Mb L: 175/1033 MS: 1 EraseBytes-
#2603424	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22062 rss: 42Mb L: 91/1033 MS: 4 PersAutoDict-ShuffleBytes-InsertByte-EraseBytes- DE: "\001\004\000\000\000\000\000\000"-
#2603623	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22064 rss: 42Mb L: 862/1033 MS: 4 ChangeByte-EraseBytes-ChangeBit-ChangeBinInt-
#2603635	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22064 rss: 42Mb L: 6/1033 MS: 2 CopyPart-EraseBytes-
#2603697	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22065 rss: 42Mb L: 129/1033 MS: 2 ChangeBinInt-EraseBytes-
#2604114	REDUCE cov: 2129 ft: 14441 corp: 3637/622Kb lim: 1076 exec/s: 22068 rss: 42Mb L: 71/1033 MS: 2 CopyPart-EraseBytes-
#2604145	NEW    cov: 2129 ft: 14442 corp: 3638/622Kb lim: 1076 exec/s: 22069 rss: 42Mb L: 526/1033 MS: 1 ChangeASCIIInt-
#2604539	REDUCE cov: 2129 ft: 14442 corp: 3638/622Kb lim: 1076 exec/s: 22072 rss: 42Mb L: 141/1033 MS: 4 CopyPart-PersAutoDict-ShuffleBytes-EraseBytes- DE: "128.0.0.5"-
#2604675	REDUCE cov: 2129 ft: 14442 corp: 3638/622Kb lim: 1076 exec/s: 21888 rss: 42Mb L: 716/1033 MS: 1 EraseBytes-
#2604739	REDUCE cov: 2129 ft: 14443 corp: 3639/623Kb lim: 1076 exec/s: 21888 rss: 42Mb L: 1073/1073 MS: 4 PersAutoDict-ShuffleBytes-ChangeBit-CopyPart- DE: "0\000\000\000"-
#2604777	REDUCE cov: 2129 ft: 14443 corp: 3639/623Kb lim: 1076 exec/s: 21888 rss: 42Mb L: 11/1073 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#2604826	REDUCE cov: 2129 ft: 14443 corp: 3639/623Kb lim: 1076 exec/s: 21889 rss: 42Mb L: 81/1073 MS: 4 CopyPart-ChangeBit-PersAutoDict-EraseBytes- DE: "1024:1"-
#2605142	REDUCE cov: 2129 ft: 14443 corp: 3639/623Kb lim: 1076 exec/s: 21891 rss: 42Mb L: 688/1073 MS: 1 EraseBytes-
#2605168	REDUCE cov: 2129 ft: 14443 corp: 3639/623Kb lim: 1076 exec/s: 21892 rss: 42Mb L: 61/1073 MS: 1 EraseBytes-
#2605584	REDUCE cov: 2129 ft: 14443 corp: 3639/623Kb lim: 1076 exec/s: 21895 rss: 42Mb L: 53/1073 MS: 1 EraseBytes-
#2605700	REDUCE cov: 2129 ft: 14443 corp: 3639/623Kb lim: 1076 exec/s: 21896 rss: 42Mb L: 830/1073 MS: 1 EraseBytes-
#2606152	NEW    cov: 2129 ft: 14444 corp: 3640/624Kb lim: 1076 exec/s: 21900 rss: 42Mb L: 818/1073 MS: 2 ChangeByte-CopyPart-
#2607073	REDUCE cov: 2129 ft: 14444 corp: 3640/624Kb lim: 1076 exec/s: 21908 rss: 42Mb L: 79/1073 MS: 1 EraseBytes-
#2607589	REDUCE cov: 2129 ft: 14444 corp: 3640/624Kb lim: 1076 exec/s: 21912 rss: 42Mb L: 7/1073 MS: 1 EraseBytes-
#2607595	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21912 rss: 42Mb L: 928/1073 MS: 1 CopyPart-
#2607841	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21914 rss: 42Mb L: 71/1073 MS: 1 EraseBytes-
#2608052	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21916 rss: 42Mb L: 16/1073 MS: 1 EraseBytes-
#2608119	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21916 rss: 42Mb L: 142/1073 MS: 2 EraseBytes-InsertByte-
#2608745	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21922 rss: 42Mb L: 12/1073 MS: 1 EraseBytes-
#2609073	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21924 rss: 42Mb L: 613/1073 MS: 3 ChangeASCIIInt-CMP-EraseBytes- DE: "t\000"-
#2609169	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21925 rss: 42Mb L: 513/1073 MS: 1 EraseBytes-
#2609320	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21927 rss: 42Mb L: 174/1073 MS: 1 EraseBytes-
#2609556	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21929 rss: 42Mb L: 30/1073 MS: 1 EraseBytes-

thread '<unnamed>' (5167) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5167== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 1 CopyPart-; base unit: 557191c1f7cca288004161bcb31972b47c466d21
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-8d20612901b8f147c228fff66aaf849c3b44692b

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-8d20612901b8f147c228fff66aaf849c3b44692b

Output of `std::fmt::Debug`:

	[49, 49, 48, 103, 121, 126, 105, 98, 152, 98, 77, 77, 77, 77, 77, 50, 55, 46, 48, 46, 48, 46, 32, 116, 32, 97, 48, 32, 110, 100, 97, 114, 100, 99, 104, 65, 100, 111, 32, 105, 111, 115, 116, 43, 32, 105, 112, 54, 45, 108, 110, 59, 10, 58, 58, 49, 9, 108, 111, 99, 32, 97, 48, 97, 108, 104, 111, 32, 115, 116, 105, 112, 49, 51, 54, 46, 48, 46, 32, 58, 52, 58, 44, 104, 111, 115, 116, 0, 0, 199, 179, 46, 46, 120, 110, 108, 0, 48, 46, 46, 120, 110, 45, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 52, 52, 52, 52, 52, 52, 52, 20, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 52, 52, 52, 52, 52, 52, 52, 52, 52, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 63, 105, 105, 105, 105, 105, 41, 105, 105, 105, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 121, 105, 105, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 52, 52, 52, 52, 52, 52, 52, 52, 52, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 63, 105, 105, 105, 105, 105, 41, 105, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 105, 105, 0, 105, 105, 105, 41, 105, 105, 105, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 104, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 52, 52, 52, 52, 52, 52, 52, 52, 52, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 63, 105, 105, 105, 105, 105, 41, 105, 105, 105, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 121, 105, 105, 105, 199, 179, 46, 46, 77, 77, 44, 134, 116, 10, 50, 46, 32, 91, 67, 58, 152, 98, 77, 77, 77, 77, 77, 77, 77, 44, 134, 116, 16, 50, 46, 32, 91, 58, 32, 58, 48, 93, 58, 50, 46, 58, 58, 49, 93, 46, 120, 110, 45, 45, 48, 48, 49, 0, 0, 0, 0, 0, 0, 0, 52, 54, 45, 105, 98, 121, 121, 121, 121, 121, 121, 121, 50, 48, 49, 56, 52, 58, 58, 50, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 44, 0, 0, 45, 105, 98, 50, 121, 121, 121, 121, 255, 98, 102, 49, 46, 10]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-8d20612901b8f147c228fff66aaf849c3b44692b

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-8d20612901b8f147c228fff66aaf849c3b44692b

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.G1uogCz9R2 corpus/dns_hosts_parse`
```
reasons:
```
19042-#2609320	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21927 rss: 42Mb L: 174/1073 MS: 1 EraseBytes-
19043-#2609556	REDUCE cov: 2129 ft: 14445 corp: 3641/625Kb lim: 1076 exec/s: 21929 rss: 42Mb L: 30/1073 MS: 1 EraseBytes-
19044-
19045:thread '<unnamed>' (5167) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
19046-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
19047-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
19048-==5167== ERROR: libFuzzer: deadly signal
19049-NOTE: libFuzzer has rudimentary signal handlers.
19050-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
19051-SUMMARY: libFuzzer: deadly signal
19052-MS: 1 CopyPart-; base unit: 557191c1f7cca288004161bcb31972b47c466d21
19053-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-8d20612901b8f147c228fff66aaf849c3b44692b
19054-
19055-────────────────────────────────────────────────────────────────────────────────
19056-
19057-Failing input:
19058-
19059-	artifacts/dns_hosts_parse/crash-8d20612901b8f147c228fff66aaf849c3b44692b
19060-
19061-Output of `std::fmt::Debug`:
19062-
19063-	[49, 49, 48, 103, 121, 126, 105, 98, 152, 98, 77, 77, 77, 77, 77, 50, 55, 46, 48, 46, 48, 46, 32, 116, 32, 97, 48, 32, 110, 100, 97, 114, 100, 99, 104, 65, 100, 111, 32, 105, 111, 115, 116, 43, 32, 105, 112, 54, 45, 108, 110, 59, 10, 58, 58, 49, 9, 108, 111, 99, 32, 97, 48, 97, 108, 104, 111, 32, 115, 116, 105, 112, 49, 51, 54, 46, 48, 46, 32, 58, 52, 58, 44, 104, 111, 115, 116, 0, 0, 199, 179, 46, 46, 120, 110, 108, 0, 48, 46, 46, 120, 110, 45, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 52, 52, 52, 52, 52, 52, 52, 20, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 52, 52, 52, 52, 52, 52, 52, 52, 52, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 63, 105, 105, 105, 105, 105, 41, 105, 105, 105, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 121, 105, 105, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 52, 52, 52, 52, 52, 52, 52, 52, 52, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 63, 105, 105, 105, 105, 105, 41, 105, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 105, 105, 0, 105, 105, 105, 41, 105, 105, 105, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 104, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 52, 52, 52, 52, 52, 52, 52, 52, 52, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 63, 105, 105, 105, 105, 105, 41, 105, 105, 105, 45, 48, 48, 54, 45, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 105, 121, 105, 105, 105, 199, 179, 46, 46, 77, 77, 44, 134, 116, 10, 50, 46, 32, 91, 67, 58, 152, 98, 77, 77, 77, 77, 77, 77, 77, 44, 134, 116, 16, 50, 46, 32, 91, 58, 32, 58, 48, 93, 58, 50, 46, 58, 58, 49, 93, 46, 120, 110, 45, 45, 48, 48, 49, 0, 0, 0, 0, 0, 0, 0, 52, 54, 45, 105, 98, 121, 121, 121, 121, 121, 121, 121, 50, 48, 49, 56, 52, 58, 58, 50, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 121, 44, 0, 0, 45, 105, 98, 50, 121, 121, 121, 121, 255, 98, 102, 49, 46, 10]
19064-
19065-Reproduce with:
19066-
19067-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-8d20612901b8f147c228fff66aaf849c3b44692b
19068-
19069-Minimize test case with:
19070-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.8CnluI69Py corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#17427	REDUCE cov: 44 ft: 64 corp: 23/568b lim: 159 exec/s: 0 rss: 42Mb L: 113/113 MS: 4 ChangeBit-ShuffleBytes-InsertByte-EraseBytes-
#18510	REDUCE cov: 44 ft: 64 corp: 23/566b lim: 166 exec/s: 0 rss: 42Mb L: 76/113 MS: 3 ChangeByte-ChangeBit-EraseBytes-
#24426	REDUCE cov: 44 ft: 64 corp: 23/565b lim: 222 exec/s: 0 rss: 42Mb L: 112/112 MS: 1 EraseBytes-
#25033	REDUCE cov: 44 ft: 64 corp: 23/564b lim: 222 exec/s: 0 rss: 42Mb L: 26/112 MS: 2 ChangeByte-EraseBytes-
#26729	REDUCE cov: 44 ft: 64 corp: 23/563b lim: 236 exec/s: 0 rss: 42Mb L: 111/111 MS: 1 EraseBytes-
#30050	REDUCE cov: 44 ft: 64 corp: 23/562b lim: 265 exec/s: 0 rss: 42Mb L: 110/110 MS: 1 EraseBytes-
#31940	REDUCE cov: 44 ft: 64 corp: 23/560b lim: 281 exec/s: 0 rss: 42Mb L: 15/110 MS: 5 CrossOver-ShuffleBytes-CopyPart-EraseBytes-CopyPart-
#33722	REDUCE cov: 44 ft: 64 corp: 23/558b lim: 297 exec/s: 0 rss: 42Mb L: 24/110 MS: 2 ShuffleBytes-EraseBytes-
#35110	REDUCE cov: 44 ft: 64 corp: 23/554b lim: 305 exec/s: 0 rss: 42Mb L: 16/110 MS: 3 InsertByte-PersAutoDict-EraseBytes- DE: "\001\000"-
#49187	REDUCE cov: 44 ft: 64 corp: 23/552b lim: 441 exec/s: 0 rss: 42Mb L: 14/110 MS: 2 ChangeBit-EraseBytes-
#50081	REDUCE cov: 44 ft: 64 corp: 23/538b lim: 449 exec/s: 0 rss: 42Mb L: 96/96 MS: 4 EraseBytes-EraseBytes-EraseBytes-CopyPart-
#56598	REDUCE cov: 44 ft: 64 corp: 23/533b lim: 513 exec/s: 0 rss: 42Mb L: 91/91 MS: 2 PersAutoDict-CrossOver- DE: "\000\000"-
#63954	REDUCE cov: 44 ft: 64 corp: 23/532b lim: 585 exec/s: 0 rss: 42Mb L: 90/90 MS: 1 EraseBytes-
#68756	REDUCE cov: 44 ft: 64 corp: 23/531b lim: 630 exec/s: 0 rss: 42Mb L: 89/89 MS: 2 ChangeByte-EraseBytes-
#82955	REDUCE cov: 44 ft: 64 corp: 23/530b lim: 765 exec/s: 0 rss: 42Mb L: 75/89 MS: 4 EraseBytes-InsertByte-ShuffleBytes-CMP- DE: "\004\000"-
#91812	REDUCE cov: 44 ft: 64 corp: 23/520b lim: 846 exec/s: 0 rss: 42Mb L: 79/79 MS: 2 EraseBytes-CrossOver-
#100384	REDUCE cov: 44 ft: 64 corp: 23/516b lim: 927 exec/s: 0 rss: 42Mb L: 25/79 MS: 2 EraseBytes-CrossOver-
#101585	REDUCE cov: 44 ft: 64 corp: 23/515b lim: 936 exec/s: 0 rss: 42Mb L: 24/79 MS: 1 EraseBytes-
#103879	REDUCE cov: 44 ft: 64 corp: 23/510b lim: 954 exec/s: 0 rss: 42Mb L: 70/79 MS: 4 EraseBytes-CrossOver-ChangeByte-CopyPart-
#108645	REDUCE cov: 44 ft: 64 corp: 23/507b lim: 999 exec/s: 0 rss: 42Mb L: 21/79 MS: 1 EraseBytes-
#113301	REDUCE cov: 44 ft: 64 corp: 23/505b lim: 1036 exec/s: 0 rss: 42Mb L: 77/77 MS: 1 EraseBytes-
#190798	REDUCE cov: 44 ft: 64 corp: 23/501b lim: 1806 exec/s: 0 rss: 42Mb L: 41/77 MS: 2 EraseBytes-CrossOver-
#201112	REDUCE cov: 44 ft: 64 corp: 23/492b lim: 1906 exec/s: 0 rss: 42Mb L: 36/77 MS: 4 CrossOver-PersAutoDict-CrossOver-EraseBytes- DE: "\001\000"-
#215733	REDUCE cov: 44 ft: 64 corp: 23/491b lim: 2046 exec/s: 0 rss: 42Mb L: 17/77 MS: 1 EraseBytes-
#219176	REDUCE cov: 44 ft: 64 corp: 23/489b lim: 2078 exec/s: 0 rss: 42Mb L: 15/77 MS: 3 ShuffleBytes-CrossOver-EraseBytes-
#224494	REDUCE cov: 44 ft: 64 corp: 23/486b lim: 2122 exec/s: 0 rss: 42Mb L: 33/77 MS: 3 EraseBytes-ChangeBinInt-ShuffleBytes-
#281121	REDUCE cov: 44 ft: 64 corp: 23/482b lim: 2683 exec/s: 0 rss: 42Mb L: 66/77 MS: 2 EraseBytes-CrossOver-
#306773	REDUCE cov: 44 ft: 64 corp: 23/480b lim: 2936 exec/s: 0 rss: 42Mb L: 29/77 MS: 2 CrossOver-EraseBytes-
#330958	REDUCE cov: 44 ft: 64 corp: 23/479b lim: 3167 exec/s: 0 rss: 42Mb L: 65/77 MS: 5 EraseBytes-ShuffleBytes-CopyPart-ShuffleBytes-ShuffleBytes-
#338456	REDUCE cov: 44 ft: 64 corp: 23/477b lim: 3233 exec/s: 0 rss: 42Mb L: 19/77 MS: 3 ChangeBit-InsertByte-EraseBytes-
#378367	REDUCE cov: 44 ft: 64 corp: 23/476b lim: 3629 exec/s: 0 rss: 42Mb L: 64/77 MS: 1 EraseBytes-
#412864	REDUCE cov: 44 ft: 64 corp: 23/475b lim: 3970 exec/s: 0 rss: 42Mb L: 63/77 MS: 2 ChangeByte-EraseBytes-
#426961	REDUCE cov: 44 ft: 64 corp: 23/473b lim: 4096 exec/s: 0 rss: 42Mb L: 31/77 MS: 2 CopyPart-EraseBytes-
#438913	REDUCE cov: 44 ft: 64 corp: 23/468b lim: 4096 exec/s: 0 rss: 42Mb L: 36/77 MS: 2 EraseBytes-CrossOver-
#441429	REDUCE cov: 44 ft: 64 corp: 23/464b lim: 4096 exec/s: 0 rss: 42Mb L: 32/77 MS: 1 EraseBytes-
#444045	REDUCE cov: 44 ft: 64 corp: 23/463b lim: 4096 exec/s: 0 rss: 42Mb L: 31/77 MS: 1 EraseBytes-
#460451	REDUCE cov: 44 ft: 64 corp: 23/461b lim: 4096 exec/s: 0 rss: 42Mb L: 29/77 MS: 1 EraseBytes-
#474058	REDUCE cov: 44 ft: 64 corp: 23/460b lim: 4096 exec/s: 0 rss: 42Mb L: 62/77 MS: 2 ChangeByte-EraseBytes-
#517607	REDUCE cov: 44 ft: 64 corp: 23/454b lim: 4096 exec/s: 0 rss: 42Mb L: 27/77 MS: 4 EraseBytes-CrossOver-EraseBytes-InsertByte-
#700866	REDUCE cov: 44 ft: 64 corp: 23/450b lim: 4096 exec/s: 0 rss: 42Mb L: 25/77 MS: 4 CrossOver-ChangeASCIIInt-ChangeByte-EraseBytes-
#703017	REDUCE cov: 44 ft: 64 corp: 23/448b lim: 4096 exec/s: 0 rss: 42Mb L: 23/77 MS: 1 EraseBytes-
#723159	REDUCE cov: 44 ft: 64 corp: 23/446b lim: 4096 exec/s: 0 rss: 42Mb L: 25/77 MS: 2 EraseBytes-CrossOver-
#743567	REDUCE cov: 44 ft: 64 corp: 23/445b lim: 4096 exec/s: 0 rss: 42Mb L: 22/77 MS: 3 EraseBytes-PersAutoDict-CopyPart- DE: "\377\377\377\377"-
#746599	REDUCE cov: 44 ft: 64 corp: 23/444b lim: 4096 exec/s: 0 rss: 42Mb L: 21/77 MS: 2 InsertByte-EraseBytes-
#749964	REDUCE cov: 44 ft: 64 corp: 23/442b lim: 4096 exec/s: 0 rss: 42Mb L: 22/77 MS: 5 CrossOver-ShuffleBytes-ShuffleBytes-PersAutoDict-EraseBytes- DE: "\377\377"-
#750527	REDUCE cov: 44 ft: 64 corp: 23/441b lim: 4096 exec/s: 0 rss: 42Mb L: 21/77 MS: 3 EraseBytes-CopyPart-ChangeBit-
#757279	REDUCE cov: 44 ft: 64 corp: 23/440b lim: 4096 exec/s: 0 rss: 42Mb L: 28/77 MS: 2 CopyPart-EraseBytes-
#759176	REDUCE cov: 44 ft: 64 corp: 23/439b lim: 4096 exec/s: 0 rss: 42Mb L: 20/77 MS: 2 ChangeBit-EraseBytes-
#772247	REDUCE cov: 44 ft: 64 corp: 23/437b lim: 4096 exec/s: 0 rss: 42Mb L: 18/77 MS: 1 EraseBytes-
#779368	REDUCE cov: 44 ft: 64 corp: 23/436b lim: 4096 exec/s: 0 rss: 42Mb L: 27/77 MS: 1 EraseBytes-
#795339	REDUCE cov: 44 ft: 64 corp: 23/435b lim: 4096 exec/s: 0 rss: 42Mb L: 17/77 MS: 1 EraseBytes-
#829627	REDUCE cov: 44 ft: 64 corp: 23/433b lim: 4096 exec/s: 0 rss: 42Mb L: 29/77 MS: 3 CopyPart-CopyPart-EraseBytes-
#846798	REDUCE cov: 44 ft: 64 corp: 23/431b lim: 4096 exec/s: 0 rss: 42Mb L: 60/77 MS: 1 EraseBytes-
#1200587	REDUCE cov: 44 ft: 64 corp: 23/430b lim: 4096 exec/s: 0 rss: 42Mb L: 59/77 MS: 4 InsertByte-CopyPart-CopyPart-EraseBytes-
#1267518	REDUCE cov: 44 ft: 64 corp: 23/428b lim: 4096 exec/s: 0 rss: 42Mb L: 57/77 MS: 1 EraseBytes-
#1410992	REDUCE cov: 44 ft: 64 corp: 23/427b lim: 4096 exec/s: 0 rss: 42Mb L: 56/77 MS: 4 ChangeBit-ChangeByte-ChangeByte-EraseBytes-
#1534684	REDUCE cov: 44 ft: 64 corp: 23/426b lim: 4096 exec/s: 0 rss: 42Mb L: 55/77 MS: 2 EraseBytes-CrossOver-
#1564424	REDUCE cov: 44 ft: 64 corp: 23/424b lim: 4096 exec/s: 0 rss: 42Mb L: 53/77 MS: 5 ChangeBit-ShuffleBytes-EraseBytes-ShuffleBytes-CrossOver-
#1828375	REDUCE cov: 44 ft: 64 corp: 23/422b lim: 4096 exec/s: 0 rss: 42Mb L: 51/77 MS: 1 EraseBytes-
#2262016	REDUCE cov: 44 ft: 64 corp: 23/420b lim: 4096 exec/s: 2262016 rss: 42Mb L: 49/77 MS: 2 ChangeBit-EraseBytes-
#3560451	REDUCE cov: 44 ft: 64 corp: 23/418b lim: 4096 exec/s: 3560451 rss: 42Mb L: 47/77 MS: 5 InsertByte-ShuffleBytes-PersAutoDict-EraseBytes-CrossOver- DE: "\377\377"-
#4091477	REDUCE cov: 44 ft: 64 corp: 23/417b lim: 4096 exec/s: 2045738 rss: 42Mb L: 46/77 MS: 2 InsertByte-EraseBytes-
#4194304	pulse  cov: 44 ft: 64 corp: 23/417b lim: 4096 exec/s: 2097152 rss: 42Mb
#4814674	REDUCE cov: 44 ft: 64 corp: 23/416b lim: 4096 exec/s: 2407337 rss: 42Mb L: 45/77 MS: 2 CopyPart-EraseBytes-
#5323832	REDUCE cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 2661916 rss: 42Mb L: 23/77 MS: 3 CopyPart-CrossOver-EraseBytes-
#8388608	pulse  cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 2097152 rss: 42Mb
#16777216	pulse  cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 2097152 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 1973790 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 1973790 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 1945184 rss: 42Mb
#233962372	DONE   cov: 44 ft: 64 corp: 23/414b lim: 4096 exec/s: 1933573 rss: 42Mb
###### Recommended dictionary. ######
"\001\000" # Uses: 3650785
"\377\377\377\377" # Uses: 3590326
"\021\000\000\000\000\000\000\000" # Uses: 3490661
"\000\000" # Uses: 3647504
"\377\377" # Uses: 3647649
"\004\000" # Uses: 3644843
###### End of recommended dictionary. ######
Done 233962372 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.8CnluI69Py corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.mlJSvOR5Vj corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#33554432	pulse  cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 299593 rss: 42Mb
#33618666	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 300166 rss: 42Mb L: 70/2877 MS: 2 EraseBytes-ChangeBinInt-
#33887226	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 299886 rss: 42Mb L: 1453/2877 MS: 5 ChangeBinInt-ChangeASCIIInt-EraseBytes-ShuffleBytes-InsertRepeatedBytes-
#33950500	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 300446 rss: 42Mb L: 256/2877 MS: 4 ChangeBinInt-PersAutoDict-EraseBytes-CopyPart- DE: "\000\000"-
#34366306	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 298837 rss: 42Mb L: 2873/2877 MS: 1 CrossOver-
#34375297	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 298915 rss: 42Mb L: 1069/2877 MS: 1 EraseBytes-
#34483229	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 299854 rss: 42Mb L: 79/2877 MS: 2 PersAutoDict-EraseBytes- DE: "\014\000\000\000\000\000\000\000"-
#34501742	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 300015 rss: 42Mb L: 120/2877 MS: 3 ChangeBinInt-EraseBytes-ChangeBinInt-
#35527194	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 298547 rss: 42Mb L: 87/2877 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\277"-
#36043572	REDUCE cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 300363 rss: 42Mb L: 46/2877 MS: 3 ChangeBinInt-ShuffleBytes-EraseBytes-
#36093052	DONE   cov: 245 ft: 693 corp: 129/26Kb lim: 4096 exec/s: 298289 rss: 42Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\022" # Uses: 54465
"\000\000" # Uses: 54486
"\001\000\000\277" # Uses: 54648
"\001\000\000\000\000\000\000(" # Uses: 54672
"\014\000\000\000\000\000\000\000" # Uses: 54770
"\003www\006google\003%om\000\000\001\000\001" # Uses: 53789
"\000\000\000\000" # Uses: 54648
"w\000\000\000" # Uses: 55119
"\004name\004|est\000\000\034\000\001" # Uses: 54272
"\001\000" # Uses: 55311
" \000\000\000\000\000\000\000" # Uses: 54779
"\003www\006google\003com\000\000\001\000\001" # Uses: 53728
"\003www\006" # Uses: 54648
"\377\377\377\377\377\377\377\377" # Uses: 54652
"\004name\004test\000\000\034\000\001" # Uses: 54210
"\003www\006glogeo\003com\000\000\001\000\001" # Uses: 53830
"T\000\000\000\000\000\000\000" # Uses: 54523
"\003www\006google\003com\000\000\001\000\300" # Uses: 54228
"\000\000\000\376" # Uses: 54713
"\012\000" # Uses: 54645
"\366\377\377\377" # Uses: 54719
"\001\000\000\000\000\000\000\000" # Uses: 54503
"\373\000\000\000" # Uses: 54648
"\376\377\377\377\377\377\377\377" # Uses: 54322
"\000\000\001\000\001" # Uses: 54567
"-\020\000\000\000\000\000\000" # Uses: 54555
"%\001\000\000\000\000\000\000" # Uses: 54157
"\000\005" # Uses: 54733
"\001\000\000\000\000\000\000\006" # Uses: 54359
"\365\000" # Uses: 54409
"\372\000\000\000" # Uses: 54096
"\004name\004test\000\000\001\000\000" # Uses: 53581
"k\000\000\000" # Uses: 53923
"\017\000\000\000" # Uses: 54033
"\003www\006google\003csm\000\000\001\000\001" # Uses: 52597
"\001\000\000A" # Uses: 53712
"\003gww\006google\003com\000\000\001\000\001" # Uses: 52742
"\004name\004t\000\000\001\000\000\000\000\001" # Uses: 53066
"!\000" # Uses: 53691
"\013\000\000\000" # Uses: 52907
"\003www\006googlz\003com\000\000\001\000\001" # Uses: 52012
"\000\000\000\000\000\000\000\001" # Uses: 53074
"\225\377\377\377" # Uses: 52943
"\000\000\000\373" # Uses: 50996
"\004name\004\347est\000\000\034\000\001" # Uses: 50450
"\000\000\000\000\000\000\000H" # Uses: 50871
"\004name\004uesd\000\000\034\000\001" # Uses: 50602
"\377\377\377\377" # Uses: 50770
"\000\000\000\000\000\000\000/" # Uses: 50924
"\377\377\377[" # Uses: 51029
"\356\377\377\377" # Uses: 50404
"\377\377\377\377\377\377\377\010" # Uses: 49804
")\000\000\000" # Uses: 50366
"\003ww:\006google\003com\000\000\001\000\001" # Uses: 48495
"\004name\004vest\000\000\034\000\001" # Uses: 47653
"\001\000\000\000\000\000\000/" # Uses: 46705
"\003www\006goog,e\003com\000\000\001\000\001" # Uses: 45975
"5\000\000\000" # Uses: 45793
"\003www\006g\233\220\230\223e\003com\000\000\001\000\001" # Uses: 38908
"\004name\004tes\003www\006g" # Uses: 37165
"\376\000\000\000\000\000\000\000" # Uses: 37534
"q\000\000\000" # Uses: 36097
"\377\377\377\377\377\377\377#" # Uses: 34673
"\005\000\000\000\000\000\000\000" # Uses: 22908
"\000\277" # Uses: 15845
"\002\000\000\000\000\000\000\000" # Uses: 11385
###### End of recommended dictionary. ######
Done 36093052 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.mlJSvOR5Vj corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.Zom3aeozMg corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#5674404	REDUCE cov: 101 ft: 283 corp: 71/1571b lim: 4096 exec/s: 1418601 rss: 43Mb L: 45/132 MS: 1 EraseBytes-
#5711561	REDUCE cov: 101 ft: 283 corp: 71/1569b lim: 4096 exec/s: 1427890 rss: 43Mb L: 43/132 MS: 2 ChangeBit-EraseBytes-
#6608013	REDUCE cov: 101 ft: 288 corp: 72/1642b lim: 4096 exec/s: 1652003 rss: 43Mb L: 73/132 MS: 2 CopyPart-EraseBytes-
#7321975	NEW    cov: 101 ft: 295 corp: 73/1715b lim: 4096 exec/s: 1464395 rss: 43Mb L: 73/132 MS: 2 ChangeASCIIInt-ChangeBit-
#7804355	REDUCE cov: 101 ft: 295 corp: 73/1709b lim: 4096 exec/s: 1560871 rss: 43Mb L: 9/132 MS: 5 EraseBytes-ChangeBit-InsertByte-CrossOver-ChangeBit-
#7974881	REDUCE cov: 101 ft: 295 corp: 73/1708b lim: 4096 exec/s: 1594976 rss: 43Mb L: 72/132 MS: 1 EraseBytes-
#8003463	REDUCE cov: 101 ft: 295 corp: 73/1707b lim: 4096 exec/s: 1600692 rss: 43Mb L: 8/132 MS: 2 CopyPart-EraseBytes-
#8388608	pulse  cov: 101 ft: 295 corp: 73/1707b lim: 4096 exec/s: 1398101 rss: 43Mb
#9447343	REDUCE cov: 101 ft: 295 corp: 73/1701b lim: 4096 exec/s: 1349620 rss: 43Mb L: 4/132 MS: 4 EraseBytes-ChangeBinInt-EraseBytes-ChangeBit-
#9568686	REDUCE cov: 101 ft: 295 corp: 73/1693b lim: 4096 exec/s: 1366955 rss: 43Mb L: 6/132 MS: 3 EraseBytes-EraseBytes-ChangeBit-
#11877053	NEW    cov: 101 ft: 299 corp: 74/1766b lim: 4096 exec/s: 1484631 rss: 43Mb L: 73/132 MS: 1 CopyPart-
#12467985	REDUCE cov: 101 ft: 299 corp: 74/1764b lim: 4096 exec/s: 1385331 rss: 43Mb L: 43/132 MS: 2 EraseBytes-CrossOver-
#12507154	REDUCE cov: 101 ft: 299 corp: 74/1758b lim: 4096 exec/s: 1389683 rss: 43Mb L: 37/132 MS: 4 ChangeBit-ShuffleBytes-ChangeByte-EraseBytes-
#13149271	REDUCE cov: 101 ft: 299 corp: 74/1753b lim: 4096 exec/s: 1461030 rss: 43Mb L: 40/132 MS: 2 ChangeByte-EraseBytes-
#13288248	REDUCE cov: 101 ft: 299 corp: 74/1752b lim: 4096 exec/s: 1476472 rss: 43Mb L: 36/132 MS: 2 ChangeBinInt-EraseBytes-
#14080334	REDUCE cov: 101 ft: 299 corp: 74/1750b lim: 4096 exec/s: 1408033 rss: 43Mb L: 38/132 MS: 1 EraseBytes-
#14237114	REDUCE cov: 101 ft: 299 corp: 74/1743b lim: 4096 exec/s: 1423711 rss: 43Mb L: 38/132 MS: 5 EraseBytes-ChangeBinInt-CMP-CopyPart-EraseBytes- DE: "\001\000\000\000\000\000\000\000"-
#14504630	REDUCE cov: 101 ft: 299 corp: 74/1742b lim: 4096 exec/s: 1450463 rss: 43Mb L: 37/132 MS: 1 EraseBytes-
#15205453	NEW    cov: 101 ft: 300 corp: 75/1885b lim: 4096 exec/s: 1382313 rss: 43Mb L: 143/143 MS: 3 ChangeBit-InsertByte-CopyPart-
#15206163	REDUCE cov: 101 ft: 300 corp: 75/1883b lim: 4096 exec/s: 1382378 rss: 43Mb L: 8/143 MS: 5 CopyPart-ChangeBinInt-CopyPart-EraseBytes-ChangeBinInt-
#15217538	REDUCE cov: 101 ft: 300 corp: 75/1869b lim: 4096 exec/s: 1383412 rss: 43Mb L: 129/132 MS: 5 CopyPart-InsertByte-CopyPart-InsertRepeatedBytes-EraseBytes-
#15225988	REDUCE cov: 101 ft: 300 corp: 75/1848b lim: 4096 exec/s: 1384180 rss: 43Mb L: 108/132 MS: 5 ChangeBinInt-ChangeBit-InsertByte-InsertByte-EraseBytes-
#15399669	REDUCE cov: 101 ft: 300 corp: 75/1841b lim: 4096 exec/s: 1399969 rss: 43Mb L: 101/132 MS: 1 EraseBytes-
#16285145	REDUCE cov: 101 ft: 300 corp: 75/1837b lim: 4096 exec/s: 1357095 rss: 43Mb L: 97/132 MS: 1 EraseBytes-
#16314396	REDUCE cov: 101 ft: 300 corp: 75/1835b lim: 4096 exec/s: 1359533 rss: 43Mb L: 95/132 MS: 1 EraseBytes-
#16481664	REDUCE cov: 101 ft: 300 corp: 75/1829b lim: 4096 exec/s: 1373472 rss: 43Mb L: 89/132 MS: 3 PersAutoDict-ChangeASCIIInt-EraseBytes- DE: "\004\000"-
#16777216	pulse  cov: 101 ft: 300 corp: 75/1829b lim: 4096 exec/s: 1398101 rss: 43Mb
#17812726	REDUCE cov: 101 ft: 300 corp: 75/1828b lim: 4096 exec/s: 1370209 rss: 43Mb L: 22/132 MS: 2 EraseBytes-CrossOver-
#17836496	REDUCE cov: 101 ft: 300 corp: 75/1824b lim: 4096 exec/s: 1372038 rss: 43Mb L: 18/132 MS: 5 PersAutoDict-InsertByte-ChangeByte-InsertByte-EraseBytes- DE: "\001\000\000\000\000\000\000\000"-
#17860638	REDUCE cov: 101 ft: 300 corp: 75/1815b lim: 4096 exec/s: 1373895 rss: 43Mb L: 9/132 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\000"-
#17866764	REDUCE cov: 101 ft: 300 corp: 75/1814b lim: 4096 exec/s: 1374366 rss: 43Mb L: 8/132 MS: 1 EraseBytes-
#18395080	REDUCE cov: 101 ft: 300 corp: 75/1811b lim: 4096 exec/s: 1415006 rss: 43Mb L: 5/132 MS: 1 EraseBytes-
#25360267	NEW    cov: 101 ft: 301 corp: 76/1884b lim: 4096 exec/s: 1334750 rss: 43Mb L: 73/132 MS: 3 CrossOver-ChangeBinInt-CopyPart-
#26545230	REDUCE cov: 101 ft: 301 corp: 76/1880b lim: 4096 exec/s: 1397117 rss: 43Mb L: 11/132 MS: 3 CrossOver-EraseBytes-ShuffleBytes-
#26782757	REDUCE cov: 101 ft: 301 corp: 76/1878b lim: 4096 exec/s: 1339137 rss: 43Mb L: 9/132 MS: 2 CrossOver-EraseBytes-
#26865248	REDUCE cov: 101 ft: 301 corp: 76/1877b lim: 4096 exec/s: 1343262 rss: 43Mb L: 8/132 MS: 1 EraseBytes-
#26936923	NEW    cov: 101 ft: 303 corp: 77/1950b lim: 4096 exec/s: 1346846 rss: 43Mb L: 73/132 MS: 5 ChangeBit-CopyPart-ChangeBit-ChangeBinInt-ShuffleBytes-
#33554432	pulse  cov: 101 ft: 303 corp: 77/1950b lim: 4096 exec/s: 1342177 rss: 43Mb
#33623430	REDUCE cov: 101 ft: 303 corp: 77/1949b lim: 4096 exec/s: 1344937 rss: 43Mb L: 36/132 MS: 2 EraseBytes-ChangeBit-
#38232509	REDUCE cov: 101 ft: 303 corp: 77/1947b lim: 4096 exec/s: 1365446 rss: 43Mb L: 34/132 MS: 4 ChangeBit-CrossOver-ChangeBit-EraseBytes-
#40109722	REDUCE cov: 101 ft: 303 corp: 77/1943b lim: 4096 exec/s: 1336990 rss: 43Mb L: 41/132 MS: 3 CrossOver-ChangeBinInt-EraseBytes-
#41385710	REDUCE cov: 101 ft: 303 corp: 77/1941b lim: 4096 exec/s: 1335022 rss: 43Mb L: 32/132 MS: 3 ChangeBit-EraseBytes-ChangeBinInt-
#41763182	REDUCE cov: 101 ft: 303 corp: 77/1935b lim: 4096 exec/s: 1347199 rss: 43Mb L: 26/132 MS: 2 ChangeBinInt-EraseBytes-
#43581410	REDUCE cov: 101 ft: 303 corp: 77/1934b lim: 4096 exec/s: 1361919 rss: 43Mb L: 44/132 MS: 3 CrossOver-ChangeByte-EraseBytes-
#48229328	REDUCE cov: 101 ft: 303 corp: 77/1932b lim: 4096 exec/s: 1339703 rss: 43Mb L: 42/132 MS: 3 CopyPart-EraseBytes-ChangeByte-
#49316515	REDUCE cov: 101 ft: 303 corp: 77/1930b lim: 4096 exec/s: 1332878 rss: 43Mb L: 34/132 MS: 2 EraseBytes-ChangeBit-
#49731729	REDUCE cov: 101 ft: 303 corp: 77/1928b lim: 4096 exec/s: 1344100 rss: 43Mb L: 6/132 MS: 4 PersAutoDict-EraseBytes-ShuffleBytes-CrossOver- DE: "\000\000\000\000\000\000\000\000"-
#49854381	REDUCE cov: 101 ft: 303 corp: 77/1926b lim: 4096 exec/s: 1347415 rss: 43Mb L: 39/132 MS: 2 EraseBytes-ChangeBit-
#55602930	REDUCE cov: 101 ft: 303 corp: 77/1923b lim: 4096 exec/s: 1356169 rss: 43Mb L: 23/132 MS: 4 EraseBytes-ShuffleBytes-CrossOver-ShuffleBytes-
#55628301	REDUCE cov: 101 ft: 303 corp: 77/1921b lim: 4096 exec/s: 1356787 rss: 43Mb L: 21/132 MS: 1 EraseBytes-
#67108864	pulse  cov: 101 ft: 303 corp: 77/1921b lim: 4096 exec/s: 1342177 rss: 43Mb
#74738594	REDUCE cov: 101 ft: 303 corp: 77/1919b lim: 4096 exec/s: 1334617 rss: 43Mb L: 43/132 MS: 3 ShuffleBytes-EraseBytes-CrossOver-
#86945596	REDUCE cov: 101 ft: 303 corp: 77/1917b lim: 4096 exec/s: 1337624 rss: 43Mb L: 4/132 MS: 2 ChangeBit-EraseBytes-
#88829989	REDUCE cov: 101 ft: 303 corp: 77/1915b lim: 4096 exec/s: 1345908 rss: 43Mb L: 6/132 MS: 3 ChangeBinInt-EraseBytes-ChangeBinInt-
#89113160	REDUCE cov: 101 ft: 303 corp: 77/1914b lim: 4096 exec/s: 1330047 rss: 43Mb L: 5/132 MS: 1 EraseBytes-
#89581496	REDUCE cov: 101 ft: 303 corp: 77/1913b lim: 4096 exec/s: 1337037 rss: 43Mb L: 4/132 MS: 1 EraseBytes-
#96126054	REDUCE cov: 101 ft: 303 corp: 77/1907b lim: 4096 exec/s: 1335084 rss: 43Mb L: 28/132 MS: 3 CrossOver-ChangeBinInt-EraseBytes-
#96152105	REDUCE cov: 101 ft: 303 corp: 77/1906b lim: 4096 exec/s: 1335445 rss: 43Mb L: 27/132 MS: 1 EraseBytes-
#104800308	REDUCE cov: 101 ft: 303 corp: 77/1898b lim: 4096 exec/s: 1343593 rss: 43Mb L: 34/132 MS: 3 ChangeBit-ChangeBit-EraseBytes-
#118457220	REDUCE cov: 101 ft: 303 corp: 77/1895b lim: 4096 exec/s: 1346104 rss: 43Mb L: 24/132 MS: 2 CrossOver-EraseBytes-
#118462826	REDUCE cov: 101 ft: 303 corp: 77/1894b lim: 4096 exec/s: 1346168 rss: 43Mb L: 23/132 MS: 1 EraseBytes-
#118486467	REDUCE cov: 101 ft: 303 corp: 77/1893b lim: 4096 exec/s: 1346437 rss: 43Mb L: 22/132 MS: 1 EraseBytes-
#118619003	REDUCE cov: 101 ft: 303 corp: 77/1892b lim: 4096 exec/s: 1332797 rss: 43Mb L: 21/132 MS: 1 EraseBytes-
#122307851	REDUCE cov: 101 ft: 303 corp: 77/1887b lim: 4096 exec/s: 1344042 rss: 43Mb L: 34/132 MS: 3 ChangeByte-CrossOver-EraseBytes-
#134217728	pulse  cov: 101 ft: 303 corp: 77/1887b lim: 4096 exec/s: 1342177 rss: 43Mb
#144858099	REDUCE cov: 101 ft: 303 corp: 77/1884b lim: 4096 exec/s: 1341278 rss: 43Mb L: 31/132 MS: 3 ChangeBinInt-EraseBytes-CrossOver-
#157676281	REDUCE cov: 101 ft: 303 corp: 77/1876b lim: 4096 exec/s: 1336239 rss: 43Mb L: 23/132 MS: 2 EraseBytes-ChangeBit-
#158847041	REDUCE cov: 101 ft: 303 corp: 77/1874b lim: 4096 exec/s: 1346161 rss: 43Mb L: 21/132 MS: 5 ChangeBit-ChangeBinInt-ChangeBit-EraseBytes-CrossOver-
#161616956	DONE   cov: 101 ft: 303 corp: 77/1874b lim: 4096 exec/s: 1335677 rss: 43Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 1916895
"\000\000\000\000" # Uses: 1901726
"\001\000\000\000$\000\001\005" # Uses: 1814735
"\004\000" # Uses: 1915729
"\000\000\000\000\000\000\000\000" # Uses: 1813380
"\001\000\000\000\000\000\000\000" # Uses: 1785685
"\023\000\000 " # Uses: 1872609
"\003\000" # Uses: 1882355
###### End of recommended dictionary. ######
Done 161616956 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.Zom3aeozMg corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.yYFYQUm45L corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\015\000\000\000" # Uses: 1118
"]\000" # Uses: 1100
"\025\000" # Uses: 1037
"X\000" # Uses: 1056
"\377\010" # Uses: 1015
"\011\000" # Uses: 1077
"\\\000" # Uses: 994
"\006\000\000\000" # Uses: 1029
"\377\377\377\034" # Uses: 994
"\000\000\000\000\000\000\000\016" # Uses: 997
"\037\000\000\000\000\000\000\000" # Uses: 971
"\000\007" # Uses: 1002
"O\000" # Uses: 937
"\030\000\000\000\000\000\000\000" # Uses: 961
"\377\377\377\377\377\377\377\020" # Uses: 967
"\236\002\000\000\000\000\000\000" # Uses: 915
"\356\003\000\000\000\000\000\000" # Uses: 922
"\323\002\000\000\000\000\000\000" # Uses: 959
"\000[" # Uses: 933
"\372\000" # Uses: 900
"\035\000" # Uses: 954
"\000\374\373\371" # Uses: 890
"#\000" # Uses: 867
"\263\000" # Uses: 891
"\001\000\000\000\000\000\000\222" # Uses: 876
"\032\000\000\000\000\000\000\000" # Uses: 779
"\000\000\000\000\000\000\000\001" # Uses: 785
"\377\377\377\003" # Uses: 822
"1\000\000\000\000\000\000\000" # Uses: 854
"\000\000\000\032" # Uses: 801
"\360\377\377\377" # Uses: 821
"\011\000\000\000" # Uses: 739
"\377O" # Uses: 835
" \000\000\000" # Uses: 818
"\377\002" # Uses: 762
"\000\000\0003" # Uses: 719
"Y\000\000\000\000\000\000\000" # Uses: 796
"\000K" # Uses: 703
"\001\000\000\020" # Uses: 688
"expect" # Uses: 729
"\377\377\377\377\377\377\377\316" # Uses: 679
"\365\000" # Uses: 662
"^\000" # Uses: 675
")\000\000\000\000\000\000\000" # Uses: 595
"|\001\000\000\000\000\000\000" # Uses: 592
"\377\377\377\377\377\377\003W" # Uses: 560
"\032\000" # Uses: 594
"\020\000" # Uses: 584
"\001\000\000Z" # Uses: 557
"\377\377\377\377\377\377\377@" # Uses: 536
"\012\000" # Uses: 583
"\377\377\377\205" # Uses: 496
"\177\000\000\000\000\000\000\001" # Uses: 483
"\000\000\000\014" # Uses: 480
"\301\002\000\000\000\000\000\000" # Uses: 429
"\001\000\000\000\000\000\000\007" # Uses: 430
"\027\000\000\000\000\000\000\000" # Uses: 429
"\376\377\377\377\377\377\377\017" # Uses: 367
"\200\000\000\000\000\000\000\000" # Uses: 379
"s\000\000\000\000\000\000\000" # Uses: 374
"\023\000\000\000" # Uses: 340
"\377\377\377\377" # Uses: 348
"\020\377\377\377\377\377\377\377" # Uses: 354
"\000\010" # Uses: 367
"\376\000\000\000" # Uses: 235
"\377\377\377\377\377\377\377\000" # Uses: 219
"P\000\000\000\000\000\000\000" # Uses: 162
"\000\000\000Y" # Uses: 127
"\377\377\377\275" # Uses: 122
"\002\252\252\252\252\252\252\252" # Uses: 73
"\001\000\000\000\000\000\000\004" # Uses: 63
"\026\000" # Uses: 66
"\021\010\000\000\000\000\000\000" # Uses: 60
"\000\000\000\000\000\000\0015" # Uses: 59
"\377W" # Uses: 55
"g\000\000\000\000\000\000\000" # Uses: 31
"\016\000\000\000" # Uses: 45
"\001\000\000\000\000\000\000\001" # Uses: 38
###### End of recommended dictionary. ######
Done 1964185 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.yYFYQUm45L corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.Mv2wGxXkDU corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 121
```
"\007\007\000\000\000K\377" # Uses: 357
"\377\377\377\001" # Uses: 357
"\000\000\000\000\000\000\000\010" # Uses: 396
"\001\002" # Uses: 382
"\377\000\000\000" # Uses: 369
"\377\377\377\377" # Uses: 382
"\007\007\007\007\007\007\023" # Uses: 372
"\001\000\000M" # Uses: 351
"\007\007\013\007\007\007\007" # Uses: 309
"\177\000\000\000" # Uses: 342
"\000\000\000\000\000\000\000T" # Uses: 330
"\007\007\007\000\007:m" # Uses: 365
"\007\000" # Uses: 356
"\000\000\000\000\000%\004\267" # Uses: 322
"\001\000\000\000\000\000\001\200" # Uses: 349
"\001\000\000\000\000\000\000\011" # Uses: 349
"\\\001\000\000\000\000\000\000" # Uses: 355
"\024\335\003\000\000\000\000\000" # Uses: 353
"\377\377\000\000" # Uses: 331
"R\000\000\000\000\000\000\000" # Uses: 326
"\001\000\000\036" # Uses: 321
"\007\007\011\007\007\007\007" # Uses: 317
"\007\377\007\007\007\007\007" # Uses: 320
"\010\000" # Uses: 308
"\007\007\365\007\007\007\007" # Uses: 323
"\000\007\007\007\003\007\007" # Uses: 317
"\000\377\377\020\000\000\020\000\377\377\377\377\377\377\377\377" # Uses: 297
"\005\000" # Uses: 294
"\001\000\000\000\000\000\000\021" # Uses: 250
"\007\007\007\000\000\000\177" # Uses: 257
"ggggg\011\011\011" # Uses: 244
"\000B" # Uses: 244
"\006\000" # Uses: 261
"\014\000" # Uses: 226
"\015\000\000\000\000\000\000\000" # Uses: 236
"\376\377\377\360" # Uses: 255
"\020\000\000\000\000\000\000\000" # Uses: 264
"\001\000\000\000\000\000\000" # Uses: 257
"\011\011\011\011\011\007\007\007\007" # Uses: 233
"set-cookie" # Uses: 227
"\007\007\000\001\001\001\007" # Uses: 257
"\007\037\000\007\007\007\007" # Uses: 261
"111111111111111111111bb; c=dte\377\000\000" # Uses: 203
"\376\377\377\377\000\000\000\000" # Uses: 206
"+\000\000\000\000\000\000\000" # Uses: 218
"\007X\007\007\007\007\007" # Uses: 182
"d\000\000\000\000\000\000\000" # Uses: 190
"7\000\000\000\000\000\000\000" # Uses: 193
"\007y\007\007\007\023\023" # Uses: 184
"-\257\010\000\000\000\000\000" # Uses: 204
"\001\000\000\333" # Uses: 167
"\265\000\000\000\000\000\000\000" # Uses: 167
"\016\000\000\000" # Uses: 194
"\004UUUUUUU" # Uses: 165
"\011\000\000\000\000\000\000\000" # Uses: 156
"\007(\007\000\007\007\007" # Uses: 144
"T\000\000\000\000\000\000\000" # Uses: 152
"\001`" # Uses: 132
"1111111111111111111111111111bb; c" # Uses: 109
"\377\377\376 " # Uses: 108
"\007\007\000\001\003GE" # Uses: 110
":status" # Uses: 110
"\000\000\000\000\000\000\006\000" # Uses: 127
"\001\000\000\000\000\000\000\363" # Uses: 100
"\007\007\007\007\007\007\377" # Uses: 115
"\007\007\000\000\000\177\007" # Uses: 101
"\000\003" # Uses: 99
"\000*" # Uses: 92
"\001\000\0007" # Uses: 56
"\377\377\377\377\377\377\3772" # Uses: 75
"\000\000\000\037" # Uses: 40
"\001\000\300\377" # Uses: 46
"\006UUUUUUU" # Uses: 41
"\001g" # Uses: 33
"111bb; c=dte\377\000\000\001\003GET\000\017www.example" # Uses: 21
"\002\252\252\252\252\252\252\252" # Uses: 27
"\377\377\377\377\377\001\006\262" # Uses: 10
"e=ff" # Uses: 16
###### End of recommended dictionary. ######
Done 1673602 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.Mv2wGxXkDU corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.PDjt7Edtm6 corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\376\377T" # Uses: 1550
"w\000\000\000\000\000\000\000" # Uses: 1545
"t\000\000\000\000\000\000\000" # Uses: 1602
"\000\000\000\000" # Uses: 1481
"\001\011" # Uses: 1458
"\377\377\000\006" # Uses: 1474
"\001\000\000\000\000\000\001E" # Uses: 1495
"W\001\000\000\000\000\000\000" # Uses: 1493
"\000\000\000\000\000\000\000\006" # Uses: 1538
"\000*)\335" # Uses: 1449
"\013\252\252\252\252\252\252\252" # Uses: 1412
"\217\000\000\000\000\000\000\000" # Uses: 1490
"\004\000\000\000" # Uses: 1384
"\000\000\001\003" # Uses: 1385
"3\000\000\000\000\000\000\000" # Uses: 1302
"\001\000\000\000\000\000\000\013" # Uses: 1369
"\001\000\000\000\000\000\000^" # Uses: 1288
"\035\224(\000" # Uses: 1331
"\377\377\377\377\377\377\377\007" # Uses: 1255
"\377\377\375u" # Uses: 1246
"\001\000\000\000\000\000\000\375" # Uses: 1212
"\000\020" # Uses: 1245
"\005UUUUUUU" # Uses: 1202
"\377tf\317" # Uses: 1123
"\275\015\000\000" # Uses: 1150
"\377\377\377\377\377\377\377\001" # Uses: 1143
"\006\000\000\000\000\000\000\000" # Uses: 1072
"\001\000\000\000\000\000\000M" # Uses: 1121
"9RR\000" # Uses: 1136
"\012\252\252\252\252\252\252\252" # Uses: 1051
"\334\000\000\000\000\000\000\000" # Uses: 1064
"\000\003\000\000" # Uses: 1079
"\00011r" # Uses: 1117
"\005\000" # Uses: 1018
"1\016\000\000" # Uses: 1031
"\270\002\001\000" # Uses: 1063
"\001d\376\363" # Uses: 1013
"\006UUUUUUU" # Uses: 973
"\001\000\000\000\000\000\000\007" # Uses: 874
"\377\377\377\377\377\377\3772" # Uses: 868
"\000p`\344" # Uses: 845
"\001\005" # Uses: 879
"-\000" # Uses: 838
"\212\377\010\000" # Uses: 821
"\001\000\000\000\000\000\000\014" # Uses: 811
"\003\000\000\000\000\000\000\000" # Uses: 811
"\337\372\376\000" # Uses: 789
"3\000" # Uses: 760
"t\007\000\000" # Uses: 698
"\377\377\377\377\377\377\377\000" # Uses: 729
"\013\000\000\000\000\000\000\000" # Uses: 714
"\000\000\007!" # Uses: 683
"\000\000\000\000\000\000\000<" # Uses: 675
"\001\000\000\000\000\000\000\004" # Uses: 673
"\000\000\000\011" # Uses: 657
"\000\000\000\000\000\000\000\016" # Uses: 695
"\273\376\371\000" # Uses: 653
"\005\000\000\000\000\000\000\000" # Uses: 652
"TUUUUUU\005" # Uses: 572
"\221\315\315\000" # Uses: 520
"\000\000\000\000\000\000\000\010" # Uses: 506
"@\377\002\000" # Uses: 468
"\000\002" # Uses: 524
"\001\000\000\000\000\000\000$" # Uses: 463
"\001\000\000\006" # Uses: 471
"\377\007" # Uses: 474
"\003\212" # Uses: 450
"\003\311" # Uses: 417
"\010\226" # Uses: 385
"Na\372\000" # Uses: 345
"0\000\000\000\000\000\000\000" # Uses: 310
"\000\023\372t" # Uses: 216
"\032\000\000\000\000\000\000\000" # Uses: 139
"\001\000\000\000\000\002)}" # Uses: 139
"c\001\001\000" # Uses: 71
"(\006\000\000\000\000\000\000" # Uses: 75
"\000\000\000\000\000\000\000T" # Uses: 13
"\022\000\000\000\000\000\000\000" # Uses: 7
###### End of recommended dictionary. ######
Done 2047409 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.PDjt7Edtm6 corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.8fyK5MiYlq corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\261\000\000\000\000\000\000\000" # Uses: 505
"\001\001" # Uses: 531
"\003\000\000\000\000\000\000\000" # Uses: 521
"\001\020" # Uses: 441
"\000\000\000\000\000\000\000y" # Uses: 534
" \000\000\000\000\000\000\000" # Uses: 438
"\000\000\000\000\000\000\000\032" # Uses: 463
"\001\000\000\030" # Uses: 455
"\024\026\000\000\000\000\000\000" # Uses: 473
"D\000\000\000\000\000\000\000" # Uses: 451
"\001\023" # Uses: 452
"c\000\000\000\000\000\000\000" # Uses: 448
"q\003" # Uses: 451
"\005\000\000\000" # Uses: 440
"\001\000\000\000\000\000\000~" # Uses: 427
"UnknownFramePayload 5" # Uses: 430
"\377\377\377\035" # Uses: 435
"\377\002" # Uses: 430
"\3772" # Uses: 401
"\030\000\000\000\000\000\000\000" # Uses: 387
"\377\377\377\377\377\377\001\305" # Uses: 386
"\001\342" # Uses: 399
"\325\000\000\000" # Uses: 389
"\001\000\000\000\000\000\001\216" # Uses: 366
"\001\000\000\000\000\000\000*" # Uses: 388
"C\003\000\000\000\000\000\000" # Uses: 360
"\000\000\000\000\000\000\000\012" # Uses: 370
"\000\000\000\000\000\000\000\015" # Uses: 367
"\367\000\000\000" # Uses: 342
"\016\000\000\000\000\000\000\000" # Uses: 358
"VUUUUUU\005" # Uses: 384
"\000\000\000\036" # Uses: 359
"p\003\000\000" # Uses: 355
"\342\002" # Uses: 333
"\375\034\000\000" # Uses: 326
"\377\377\377\006" # Uses: 316
"\001HTT" # Uses: 335
"\214\000\000\000\000\000\000\000" # Uses: 320
"\013\252\252\252\252\252\252\252" # Uses: 298
"\223\000\000\000\000\000\000\000" # Uses: 283
"\243\000\000\000\000\000\000\000" # Uses: 253
"y\003" # Uses: 270
"\001\000\000\007" # Uses: 227
"\000\026" # Uses: 257
"\001\000\000\000\000\000\016|" # Uses: 225
"z\003" # Uses: 225
"\001\252\252\252\252\252\252\253" # Uses: 215
"\015\000\000\000\000\000\000\000" # Uses: 222
"\033\000\000\000" # Uses: 192
"\000\000\000\003" # Uses: 195
"I\000\000\000\000\000\000\000" # Uses: 188
"\377\377\377\001" # Uses: 179
"h\000\000\000\000\000\000\000" # Uses: 136
"\007\017" # Uses: 130
"\000\000\000\000\000\000\003\360" # Uses: 130
"\000\000\000\000\000\000\0002" # Uses: 138
"\001\000\000\003" # Uses: 112
"\373\005\000\000" # Uses: 97
"U\000\000\000\000\000\000\000" # Uses: 109
"\001\000\000\000\000\000\001$" # Uses: 94
"\000\000\000\000\000\000\000&" # Uses: 102
"\017\000\000\000\000\000\000\000" # Uses: 68
"\000\000\001\311" # Uses: 92
"\000\000\000\000\000\000\000(" # Uses: 77
"\001\000\001\026" # Uses: 80
"\000\000#5" # Uses: 57
"\002}" # Uses: 62
"\001\000\000\004" # Uses: 49
"\001\000\000\017" # Uses: 46
"\377\377\002\"" # Uses: 33
"S\000\000\000\000\000\000\000" # Uses: 44
"\034\000" # Uses: 31
"\\\003" # Uses: 28
"\000\226" # Uses: 33
"\376\377\377\377\377\377\377\017" # Uses: 16
"\210$" # Uses: 11
"\3773" # Uses: 2
"\201\000\000\000\000\000\000\000" # Uses: 2
###### End of recommended dictionary. ######
Done 3594595 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.8fyK5MiYlq corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.GOrnFEtnRY corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#18505101	REDUCE cov: 134 ft: 573 corp: 149/15707b lim: 4096 exec/s: 179661 rss: 42Mb L: 175/2174 MS: 2 CopyPart-EraseBytes-
#18555577	REDUCE cov: 134 ft: 573 corp: 149/15706b lim: 4096 exec/s: 180151 rss: 42Mb L: 48/2174 MS: 1 EraseBytes-
#18670548	REDUCE cov: 134 ft: 573 corp: 149/15700b lim: 4096 exec/s: 179524 rss: 42Mb L: 238/2174 MS: 1 EraseBytes-
#19161555	REDUCE cov: 134 ft: 573 corp: 149/15691b lim: 4096 exec/s: 179079 rss: 42Mb L: 315/2174 MS: 2 EraseBytes-CrossOver-
#19184136	REDUCE cov: 134 ft: 573 corp: 149/15689b lim: 4096 exec/s: 179290 rss: 42Mb L: 144/2174 MS: 1 EraseBytes-
#19240605	REDUCE cov: 134 ft: 573 corp: 149/15678b lim: 4096 exec/s: 179818 rss: 42Mb L: 304/2174 MS: 4 CrossOver-ChangeBinInt-EraseBytes-CopyPart-
#19260621	REDUCE cov: 134 ft: 573 corp: 149/15672b lim: 4096 exec/s: 180005 rss: 42Mb L: 1402/2174 MS: 1 EraseBytes-
#19352089	REDUCE cov: 134 ft: 573 corp: 149/15668b lim: 4096 exec/s: 179186 rss: 42Mb L: 171/2174 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#19580886	REDUCE cov: 134 ft: 573 corp: 149/15667b lim: 4096 exec/s: 179641 rss: 42Mb L: 70/2174 MS: 2 EraseBytes-CopyPart-
#19596087	REDUCE cov: 134 ft: 573 corp: 149/15654b lim: 4096 exec/s: 179780 rss: 42Mb L: 291/2174 MS: 1 EraseBytes-
#19687536	REDUCE cov: 134 ft: 573 corp: 149/15651b lim: 4096 exec/s: 180619 rss: 42Mb L: 1418/2174 MS: 4 PersAutoDict-EraseBytes-ShuffleBytes-InsertRepeatedBytes- DE: "W\372\006\000\000\000\000\000"-
#19776664	REDUCE cov: 134 ft: 573 corp: 149/15640b lim: 4096 exec/s: 179787 rss: 42Mb L: 26/2174 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#20108776	REDUCE cov: 134 ft: 573 corp: 149/15631b lim: 4096 exec/s: 179542 rss: 42Mb L: 17/2174 MS: 2 CopyPart-EraseBytes-
#20319866	REDUCE cov: 134 ft: 573 corp: 149/15630b lim: 4096 exec/s: 179821 rss: 42Mb L: 102/2174 MS: 5 ChangeByte-ChangeByte-EraseBytes-CopyPart-InsertByte-
#20348634	REDUCE cov: 134 ft: 573 corp: 149/15627b lim: 4096 exec/s: 180076 rss: 42Mb L: 37/2174 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#20369682	REDUCE cov: 134 ft: 573 corp: 149/15623b lim: 4096 exec/s: 180262 rss: 42Mb L: 33/2174 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\377\377"-
#20405300	REDUCE cov: 134 ft: 573 corp: 149/15614b lim: 4096 exec/s: 180577 rss: 42Mb L: 24/2174 MS: 3 InsertByte-EraseBytes-ChangeASCIIInt-
#20633077	REDUCE cov: 134 ft: 573 corp: 149/15613b lim: 4096 exec/s: 180991 rss: 42Mb L: 16/2174 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\001\020"-
#20764338	REDUCE cov: 134 ft: 573 corp: 149/15612b lim: 4096 exec/s: 180559 rss: 42Mb L: 69/2174 MS: 1 EraseBytes-
#20954792	REDUCE cov: 134 ft: 573 corp: 149/15601b lim: 4096 exec/s: 180644 rss: 42Mb L: 13/2174 MS: 4 ChangeASCIIInt-PersAutoDict-ChangeASCIIInt-EraseBytes- DE: "\377\032"-
#21224610	REDUCE cov: 134 ft: 573 corp: 149/15598b lim: 4096 exec/s: 181406 rss: 42Mb L: 10/2174 MS: 3 ChangeBinInt-EraseBytes-ChangeASCIIInt-
#21394268	REDUCE cov: 134 ft: 573 corp: 149/15597b lim: 4096 exec/s: 181307 rss: 42Mb L: 268/2174 MS: 3 CopyPart-InsertByte-EraseBytes-
#21415712	REDUCE cov: 134 ft: 573 corp: 149/15596b lim: 4096 exec/s: 181489 rss: 42Mb L: 9/2174 MS: 4 ShuffleBytes-CrossOver-ChangeByte-EraseBytes-
#21505624	REDUCE cov: 134 ft: 573 corp: 149/15595b lim: 4096 exec/s: 180719 rss: 42Mb L: 267/2174 MS: 2 ChangeASCIIInt-EraseBytes-
#21639156	REDUCE cov: 134 ft: 573 corp: 149/15594b lim: 4096 exec/s: 180326 rss: 42Mb L: 487/2174 MS: 2 ChangeASCIIInt-EraseBytes-
#21665008	REDUCE cov: 134 ft: 573 corp: 149/15583b lim: 4096 exec/s: 180541 rss: 42Mb L: 260/2174 MS: 2 ChangeASCIIInt-EraseBytes-
#21741668	REDUCE cov: 134 ft: 573 corp: 149/15579b lim: 4096 exec/s: 181180 rss: 42Mb L: 262/2174 MS: 5 ShuffleBytes-CopyPart-PersAutoDict-CopyPart-EraseBytes- DE: "\377\377\377\377\377\377\377?"-
#21823333	DONE   cov: 134 ft: 573 corp: 149/15579b lim: 4096 exec/s: 180358 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377?" # Uses: 40605
"\360\005\000\000\000\000\000\000" # Uses: 40994
"\001\000\000\000\000\000\000\000" # Uses: 40754
"\000\000" # Uses: 42003
"\377\377" # Uses: 42141
"\001\031" # Uses: 41904
"\000\000\000\000\000\000\000\002" # Uses: 41107
"\002\000\000\000\000\000\000\000" # Uses: 40978
"\001\000\000\000" # Uses: 41528
"\012\000\000\000\000\000\000\000" # Uses: 40779
"\377\032" # Uses: 41748
"\001\000\000\000\000\000\000\001" # Uses: 40901
"\001\000\000\016" # Uses: 42100
"\013\000" # Uses: 42020
"\000\000\000\000" # Uses: 42004
"\000\000\000\000\000\000\000K" # Uses: 40609
"\000R" # Uses: 41930
"\007\000" # Uses: 41434
"\001\000" # Uses: 42095
"\000\000\000\000\000\000'\223" # Uses: 40581
"\002@\000\000\000\000\000\000" # Uses: 40588
"\005\000\000\000\000\000\000\000" # Uses: 41018
"\001\014" # Uses: 41830
"\377\377\377\377\377\377\377\000" # Uses: 40790
"\370\377\377\377\377\377\377\177" # Uses: 40359
"\013\000\000\000\000\000\000\000" # Uses: 40159
"\000\000\000\000\000\000\000\027" # Uses: 40512
"\377\377\377\377" # Uses: 41069
"\000\000\000\000\000\000\000\000" # Uses: 40218
"\365\000\000\000\000\000\000\000" # Uses: 40155
"\000\270" # Uses: 41021
"\377\026" # Uses: 40706
"W\372\006\000\000\000\000\000" # Uses: 39773
"\001\000\000\000\000\000\000\017" # Uses: 39164
"\377\377\377\377\377\377\377\377" # Uses: 39888
"\230\004" # Uses: 39895
"\0038" # Uses: 40452
"\003\000\000\000\000\000\000\000" # Uses: 39293
"\"\000" # Uses: 40099
"\004\000" # Uses: 40031
"\377\377\377\227" # Uses: 39035
"Y\004" # Uses: 38033
"\377\377\377\002" # Uses: 37447
"\200\377\377\377\377\377\377\370" # Uses: 35420
"\001\000\000\000\000\000\001\020" # Uses: 34939
"\000\037" # Uses: 30160
"\035\000\000\000\000\000\000\000" # Uses: 23958
"$\000\000\000" # Uses: 23150
"\007\000\000\000\000\000\000\000" # Uses: 22156
###### End of recommended dictionary. ######
Done 21823333 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.GOrnFEtnRY corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.JpHXUAvWFd corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"content-dengve" # Uses: 320
"content-deng" # Uses: 324
"\034\000\000\000" # Uses: 366
"\000\000\000r" # Uses: 374
"co" # Uses: 325
"he" # Uses: 349
"conte" # Uses: 342
"content-ncodng" # Uses: 305
"proxy-authenvicat" # Uses: 327
"\370\377\377\377\377\377\377\177" # Uses: 293
"proxy-authenticaty-authenticae" # Uses: 286
"eave" # Uses: 299
"M\000\000\000\000\000\000\000" # Uses: 291
"se" # Uses: 268
"\011\000\000\000\000\000\000\000" # Uses: 295
"\001\000\000\000\000\000\000\022" # Uses: 278
"tranggte" # Uses: 246
"\377\016" # Uses: 246
"\001\000" # Uses: 276
"\377\377\377\377\377\377\377\007" # Uses: 274
"conte0" # Uses: 242
"\377\377\377\011" # Uses: 264
"\377\377\377\377\377\377\377a" # Uses: 260
"\377\377\0138" # Uses: 272
"\004\000\000\000" # Uses: 263
"ngth" # Uses: 282
"transfe" # Uses: 237
"\377\377\377\377\377\377\377\006" # Uses: 272
"\377\377\377\000" # Uses: 235
"$d2dduthe" # Uses: 242
"nt-dengte" # Uses: 211
"VUUUUUU\005" # Uses: 218
"\010\000\000\000" # Uses: 242
"\377\377\377\362" # Uses: 220
"'\250\023\343" # Uses: 205
"thetave" # Uses: 174
"z\000\000\000\000\000\000\000" # Uses: 217
"enntiautave" # Uses: 196
"eng" # Uses: 192
"\322\037\374\260" # Uses: 200
"\001\004" # Uses: 174
"tth" # Uses: 174
"\217\376\377\377" # Uses: 182
"\001\000\000\000\000\000\000\004" # Uses: 155
"\377\377\377\201" # Uses: 163
"thentitaauve" # Uses: 210
"trat-ncodn" # Uses: 132
"con" # Uses: 144
"\001\035" # Uses: 163
"\007\000" # Uses: 112
"\377\377\377\377\377\010o\320" # Uses: 138
"thegt" # Uses: 125
"tr" # Uses: 115
"transfern0" # Uses: 123
"\310\000" # Uses: 113
"\377\377\377\377\377\377\377(" # Uses: 125
"ngt" # Uses: 106
"cootent-length" # Uses: 106
"\377\377\377\377\377\377\377\003" # Uses: 133
"\001\003" # Uses: 82
"coltent-dength" # Uses: 95
"location" # Uses: 60
"s-te" # Uses: 88
"coth" # Uses: 86
"ransfe" # Uses: 78
"oxy-authenticate" # Uses: 71
"v?W\223" # Uses: 71
"\000\000\000W" # Uses: 61
"#ontent-lenlth" # Uses: 66
"\035\000" # Uses: 53
"henti" # Uses: 53
"\377\005" # Uses: 40
"set-cookcqntentl-engtthie" # Uses: 48
"\376\377\377\357" # Uses: 39
"\377\007" # Uses: 37
"t#ontent-lenlt" # Uses: 26
"\000\005" # Uses: 20
"cocontent-leng" # Uses: 3
###### End of recommended dictionary. ######
Done 1633970 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.JpHXUAvWFd corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.A7qm5HP0bM corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 122
```
"htt0." # Uses: 1230
"\340\227\377\377\377\254\254\254\254\254\254\254\251\254\254\254\254\254\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377" # Uses: 1111
"9999994998\"" # Uses: 1247
"\000\000\001\224" # Uses: 1212
"(y" # Uses: 1232
"Moved" # Uses: 1249
"\002\000\000\000\000\000\000\000" # Uses: 1245
"\002\377\377\377\377\377\377\377" # Uses: 1224
"TTP/2.1  200 OK" # Uses: 1222
"\177\001" # Uses: 1195
"\377\377\377\307" # Uses: 1208
"\001\000" # Uses: 1167
"\010\000\000\000" # Uses: 1239
"-85H" # Uses: 1224
"\377\377\002\220" # Uses: 1180
"\002-" # Uses: 1201
"\252\252\252\252\252\252\252\002" # Uses: 1075
"yn:A" # Uses: 1113
"00000000000000000000000                         \"   \331\337\337\337\337\337\337\337    " # Uses: 939
"\013\011\031" # Uses: 1009
"6\310\263\316" # Uses: 1081
"\017\271l\030" # Uses: 1073
": Cz." # Uses: 1073
"n: ed" # Uses: 1082
"hEt0." # Uses: 994
"\013  5" # Uses: 1039
"\376\377\377\377\377\377\377\003" # Uses: 1041
"3y" # Uses: 1021
"\002," # Uses: 992
"o: 1" # Uses: 958
"\014\011\031\011\011\011\011I\011\011-8a6.1 30oion:" # Uses: 956
"\377\377\377\377\377\377\377\312" # Uses: 969
"y\375" # Uses: 992
"xHTTP0 31n:" # Uses: 957
"\001\000\000\310" # Uses: 939
"\014\011\031\011\011\011\011\011\011\011-4a6.1 30oion:" # Uses: 889
"ATP/1.1  200 OK" # Uses: 891
"h2.on:" # Uses: 865
"\000\000\0015" # Uses: 863
"5\373^8" # Uses: 823
"\377\377\377\010" # Uses: 843
"000000000001281518122\011\013\011\011\011\011 30\317 [[\236a" # Uses: 742
"-TCoc" # Uses: 834
"!\000\000\000\000\000\000\000" # Uses: 767
"Movea" # Uses: 757
"\005p!\007" # Uses: 719
"\020\000\000\000\000\000\000\000" # Uses: 680
"http:/1.xn:" # Uses: 648
"3\001" # Uses: 668
"eg" # Uses: 619
"ca" # Uses: 567
"\340\227\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\254x,\263\220\211\225d" # Uses: 521
"\001." # Uses: 537
"\377\377\377Z" # Uses: 531
"TTP/0.1  200 OK" # Uses: 443
"-848C" # Uses: 501
"\310\000\000\000" # Uses: 491
"\211\000\000\000" # Uses: 448
"oc/ oc/" # Uses: 429
"\353\002\000\000\000\000\000\000" # Uses: 432
"\367\377\377\377\377\377\377\177" # Uses: 363
"TTP/1.1 \031200 OK" # Uses: 385
"\340\227\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377y\375\377\377\377\377\377\377\377\377\254x,Moved" # Uses: 338
"\340\227\377\377\377\254\254\014\011\031\011\011\011\011\011\011\011-8a6.1 30oion:\254\254\254\254\254\251HTTP/1.1 20 chunked" # Uses: 279
"j\000\000\000\000\000\000\000" # Uses: 308
"\001\000\000\003" # Uses: 307
"\000-" # Uses: 293
"l\000\000\000\000\000\000\000" # Uses: 249
"\001\000\000e" # Uses: 242
"\364e" # Uses: 226
"\014\011o]:\011\014\011\014" # Uses: 184
"\000\000\000\013" # Uses: 168
"\000\000\000\001" # Uses: 134
"hocat" # Uses: 84
"\013                                  \014\014L\014\014 w]c" # Uses: 54
"\001\000\000\000\000\000\000." # Uses: 56
"\013\013\013\013\013\013{OK" # Uses: 54
"-4" # Uses: 31
###### End of recommended dictionary. ######
Done 3909252 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.A7qm5HP0bM corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.R3aQPh0kxz corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"X\000\000\000\000\000\000\000" # Uses: 1479
"\003\000\000\000\000\000\000\000" # Uses: 1571
"T\001\321\242" # Uses: 1614
"\000\001" # Uses: 1595
"\344\000\000\000\000\000\000\000" # Uses: 1521
"\006\000\000\000" # Uses: 1491
"\376\377\377\377\377\377\377\003" # Uses: 1534
"\001\000\000\003" # Uses: 1417
"\000\000\000\012" # Uses: 1465
"\377\377\377\377\377\377\377\001" # Uses: 1447
"\001\000\000\000\000\000\000%" # Uses: 1422
"\377\377\377\000" # Uses: 1331
"\000\000\000\000\000\000\001!" # Uses: 1381
"\037\000\000\000\000\000\000\000" # Uses: 1256
"\004\000\000\000\000\000\000\000" # Uses: 1352
"\000\000\000\000\000\000\002)" # Uses: 1327
"\377\377\377\001" # Uses: 1250
"R\000\000\000\000\000\000\000" # Uses: 1284
"D\330\241\226" # Uses: 1219
"\264\215N(" # Uses: 1169
"T\245\245\245\245\245\245TP/1" # Uses: 1149
"\377\021" # Uses: 1226
"1~" # Uses: 1141
"\352\016\210\344" # Uses: 1109
"\001\000\000\000\000\000\000\005" # Uses: 1182
"\376\377\377\377\377\377\377\377" # Uses: 1108
"UUUUUUU\005" # Uses: 1114
"-\011\011\011\013\011 1" # Uses: 1122
"m\012\237\327" # Uses: 1106
"2/100!OK" # Uses: 1066
"\261\342\012\215" # Uses: 1069
"\021\000\000\000\000\000\000\000" # Uses: 1090
"L4\3364" # Uses: 1072
"\377\377\377\377\377\377\001 " # Uses: 970
"\002\000\000\000\000\000\000\000" # Uses: 972
"\015\034L\300" # Uses: 912
"\302FUW" # Uses: 909
"\316\316\316\316" # Uses: 863
"\377\377" # Uses: 949
"\241\242\346." # Uses: 852
"\377\377\377\377\377\377\377%" # Uses: 855
"\344\003\000\000\000\000\000\000" # Uses: 802
"\377\377\377\234" # Uses: 797
"ue+^" # Uses: 799
"m\013\342\367" # Uses: 810
"\377\377\377\377\377\377\377\025" # Uses: 770
"\017\000\000\000\000\000\000\000" # Uses: 789
"\007\000\000\000" # Uses: 716
"00 \231\323" # Uses: 755
"\377\377\377\006" # Uses: 681
"\270\002\000\000\000\000\000\000" # Uses: 662
"\252@\237," # Uses: 679
"\377\377\036\220" # Uses: 616
"PoE\253" # Uses: 606
"\377\377\377\022" # Uses: 616
"\024\000\000\000\000\000\000\000" # Uses: 570
"\013\011\011\011\011\011 \013\011 -00" # Uses: 588
"\377\006" # Uses: 474
"\377\377\377\377\377\377\377\017" # Uses: 451
"\325V4\200" # Uses: 427
"\013\000\000\000" # Uses: 391
"5555555555515)555551" # Uses: 419
"\001\024" # Uses: 394
"5\233`\255" # Uses: 368
"\233\376\377\377" # Uses: 364
"\000\000\000\005" # Uses: 328
"\013\011\011\011\011\011\011\011\011\011\011\011\011\013\011 1" # Uses: 344
"\000\000\000d" # Uses: 252
"\013\011\011\011+\011\011\011\031" # Uses: 251
"\002\000\000\000" # Uses: 190
"\234\377\377\377" # Uses: 164
"v\277\027\360" # Uses: 159
"&\011\013\011 -000000\005555555551" # Uses: 99
"\000\000\000\001" # Uses: 106
"\377\377\377\377\377\377\377\177" # Uses: 79
"\224\373t\203" # Uses: 59
"\210\371\364\324" # Uses: 19
"&\011\013\011 -00000055\377HTTPngK" # Uses: 6
###### End of recommended dictionary. ######
Done 2382785 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.R3aQPh0kxz corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.ykra3WhAOq corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\000" # Uses: 67102
"\001\000\000\000\000\000\000\000" # Uses: 66674
"\002\000\000\000\000\000\000\000" # Uses: 66995
"\000\000\000\000\000\000\000\002" # Uses: 66908
"\377\377\377\377\377\377\377\001" # Uses: 67161
"\000\000" # Uses: 67422
"\377\377\377\377\377\377\377\017" # Uses: 66794
"\001\000\000\000\000\000\000(" # Uses: 66984
"\377\377\377\377\377\377\377\377" # Uses: 67097
"\377\377\377\377" # Uses: 67280
"\003\000\000\000\000\000\000\000" # Uses: 66909
"\001\003" # Uses: 67888
"\001\000\000\000\000\000\000%" # Uses: 66689
"\025\000\000\000\000\000\000\000" # Uses: 67040
"H\001\000\000\000\000\000\000" # Uses: 66583
"\015\000\000\000\000\000\000\000" # Uses: 66518
"\000\000\000\000\000\000\000\010" # Uses: 66581
"\000\000\000\000\000\000\000\024" # Uses: 66599
"l\015\000\000\000\000\000\000" # Uses: 66552
"k\000\000\000\000\000\000\000" # Uses: 66695
"\000\000\000\000\000\000\000\027" # Uses: 66288
"\001\000\000\000\000\000\000\017" # Uses: 66663
"\001\000\000\000\000\000\000\013" # Uses: 66241
"\010\000\000\000\000\000\000\000" # Uses: 65758
"\001\000\000\000\000\000\000\001" # Uses: 65761
"\377\377\377\377\377\377\377\000" # Uses: 65518
"\377\377\377\377\377\377\377\023" # Uses: 65604
"\001\000\000\022" # Uses: 65333
"chr\001\000\000\000m.or\003" # Uses: 64102
"?\000\000\000\000\000\000\000" # Uses: 65322
"\000\000\000\354" # Uses: 65300
"\377\017" # Uses: 65136
"\377\377\377\377\377\377\377\004" # Uses: 64389
"\005\000\000\000\000\000\000\000" # Uses: 64381
"\000\000\000\216" # Uses: 64769
"\001\000\000\000\000\000\000\004" # Uses: 64256
"\000\000\000\000\000\000\000\021" # Uses: 64285
"\352\377\377\377" # Uses: 64598
"\177\377\377\377\377\377\377\370" # Uses: 63305
"\342\377\377\377" # Uses: 62997
"s\377\377\377" # Uses: 62785
"\377\377\377\264" # Uses: 62962
"\017\000\000\000\000\000\000\000" # Uses: 62950
"\376\377\377\353" # Uses: 62962
"\377\377\377\377\377\377\377\007" # Uses: 62388
"chr\177mium.or\003" # Uses: 61177
"c\211homiuc.or\003" # Uses: 61070
"/\000\000\000\000\000\000\000" # Uses: 61997
"\000\000\000\333" # Uses: 62608
"\001o" # Uses: 61981
"\233\000\000\000\000\000\000\000" # Uses: 61791
"\017\000" # Uses: 61759
"chromium.org" # Uses: 59930
"\030\000" # Uses: 60937
"\001C" # Uses: 60075
"%\000" # Uses: 59268
"\000\000\000\000\000\000\000x" # Uses: 58751
"chromium.or\002" # Uses: 55642
"\010\000" # Uses: 56390
"3\000\000\000\000\000\000\000" # Uses: 55208
"\022\000\000\000\000\000\000\000" # Uses: 55593
"\376\377\377\342" # Uses: 54494
"\001\000\000\000\000\000\000\014" # Uses: 53887
"\000\000\000\265" # Uses: 53294
"\004\000\000\000\000\000\000\000" # Uses: 53145
"\000\000\000\000\000\000\000M" # Uses: 51595
"\001\036" # Uses: 51435
"chromiu\001" # Uses: 49429
"\377\377\377\377\377\377\377\003" # Uses: 48069
"\004UUUUUUU" # Uses: 46903
"\177\377\377\377\377\377\377\376" # Uses: 46378
"horg\000" # Uses: 45996
"\010\011\005\210" # Uses: 40949
"z\000" # Uses: 37403
"K\000\000\000\000\000\000\000" # Uses: 36074
"\000\000\000\000\000\000\000S" # Uses: 32439
"\377\377\3771" # Uses: 32360
"\000\000\000\345" # Uses: 21927
###### End of recommended dictionary. ######
Done 56144955 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.ykra3WhAOq corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.QfXkOPTYII corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000\000\000\000\001\323" # Uses: 2228
"\015\314\314\313" # Uses: 2273
"\244ue\002" # Uses: 2370
"Nwnce" # Uses: 2359
"\377\377\235\342" # Uses: 2237
"\377\377\377\377..\216\032" # Uses: 2191
"ecSen" # Uses: 2247
"NotAfen" # Uses: 2121
"\377\377\377\377~\377\377\377" # Uses: 2066
"\001\000\000\000\000\000\000%" # Uses: 2102
"S\000" # Uses: 2232
"Nwt" # Uses: 2317
"#\001\000\000\000\000\000\000" # Uses: 2172
"more" # Uses: 2189
"wion" # Uses: 2151
"\012\001\000\000" # Uses: 2231
"otAft" # Uses: 2166
"NotBloFo" # Uses: 2026
"\000\000\000\000//\336\367" # Uses: 2051
"bool" # Uses: 2177
"\001\000\000\000\000\000\000\206" # Uses: 2093
"}\000" # Uses: 2073
"Noec" # Uses: 2040
"bo" # Uses: 2034
"\001\000\000\004" # Uses: 2031
"S~~nc" # Uses: 1893
"\207\224 oY*\000\000" # Uses: 1799
"\000\000\001\000" # Uses: 1932
"\377\377\377\377\377\377\377\007" # Uses: 1809
"\000\000\000\000\000\000\000\020" # Uses: 1817
"Afte" # Uses: 1877
"53" # Uses: 1853
"NotAf]tlockedSPKIsVeRne" # Uses: 1564
"\001\000\000\006" # Uses: 1899
"VersS~en" # Uses: 1660
"\013\000\000\000\000\000\000\000" # Uses: 1733
":q\036oY*\000\000" # Uses: 1614
"S~~nce" # Uses: 1724
"&\000\000\000\000\000\000\000" # Uses: 1663
"\000\000\000\000\000\000\000\006" # Uses: 1614
"\001\000\000\010" # Uses: 1655
"mnl" # Uses: 1710
"lfAt" # Uses: 1719
"\001\000*Yo!gy" # Uses: 1629
"No$tAf]t" # Uses: 1603
"S[122.1354" # Uses: 1566
"\001\000\000\000\000\000\0008" # Uses: 1528
"appNa~" # Uses: 1537
"\001\000\000\001" # Uses: 1504
"\377\377\377\377\377\377\377w" # Uses: 1321
"\000\000\000\000\000\006J-" # Uses: 1428
"N0nce" # Uses: 1495
"+\000" # Uses: 1506
"\000\000\000\032" # Uses: 1350
"~n09ul" # Uses: 1300
"7\377\377\377" # Uses: 1433
"\001\000\000\013" # Uses: 1257
"Sefce" # Uses: 1256
"NotAft" # Uses: 1201
"\377\015" # Uses: 1186
"Sull" # Uses: 1047
"S~" # Uses: 1099
"\377\377\377\377\377\377\377;" # Uses: 969
"Noten" # Uses: 1017
"NotAlfto" # Uses: 883
"\000\000\000\014" # Uses: 971
"\211\000\000\000" # Uses: 769
"\000\000\001\240" # Uses: 758
"Seq5en" # Uses: 496
"\001\000\000\000\000\000\000\021" # Uses: 509
"X\000\000\000" # Uses: 379
"\000\005" # Uses: 317
"\005\000" # Uses: 219
"\014\314\314\313" # Uses: 200
"\001\000\000\015" # Uses: 200
"VotAon" # Uses: 121
"\366\000\000\000\000\000\000\000" # Uses: 115
"\377\377\377\177\000\000\000\000" # Uses: 28
###### End of recommended dictionary. ######
Done 6110905 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.QfXkOPTYII corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.mAcick3cuT corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#2556890	REDUCE cov: 187 ft: 586 corp: 93/20Kb lim: 4096 exec/s: 75202 rss: 43Mb L: 128/1600 MS: 4 ShuffleBytes-InsertRepeatedBytes-PersAutoDict-PersAutoDict- DE: "\007\000\000\000\000\000\000\000"-"\002\000"-
#2560052	REDUCE cov: 187 ft: 586 corp: 93/20Kb lim: 4096 exec/s: 75295 rss: 43Mb L: 101/1600 MS: 2 ChangeASCIIInt-EraseBytes-
#2680665	REDUCE cov: 187 ft: 586 corp: 93/20Kb lim: 4096 exec/s: 74462 rss: 43Mb L: 99/1600 MS: 3 ChangeByte-ChangeASCIIInt-EraseBytes-
#2853752	NEW    cov: 187 ft: 588 corp: 94/20Kb lim: 4096 exec/s: 75098 rss: 43Mb L: 96/1600 MS: 2 CMP-CopyPart- DE: "\366\377\377\377"-
#2900676	REDUCE cov: 187 ft: 588 corp: 94/20Kb lim: 4096 exec/s: 74376 rss: 43Mb L: 128/1600 MS: 4 ChangeBit-CrossOver-ChangeASCIIInt-EraseBytes-
#2915173	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 74748 rss: 43Mb L: 165/1600 MS: 2 PersAutoDict-InsertRepeatedBytes- DE: "\000\000\000\000\000\000\000\010"-
#2930646	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 75144 rss: 43Mb L: 98/1600 MS: 3 ShuffleBytes-InsertByte-EraseBytes-
#3060542	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 74647 rss: 43Mb L: 97/1600 MS: 1 EraseBytes-
#3247507	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 75523 rss: 43Mb L: 1504/1600 MS: 5 PersAutoDict-CrossOver-ChangeASCIIInt-InsertByte-EraseBytes- DE: "\000\000\000\000\000\000\000X"-
#3384939	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 75220 rss: 43Mb L: 96/1600 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#4194304	pulse  cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 74898 rss: 43Mb
#5208158	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 74402 rss: 43Mb L: 1396/1600 MS: 4 ChangeByte-PersAutoDict-CopyPart-EraseBytes- DE: "\377\377\377\377\377\377\377\331"-
#5225425	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 74648 rss: 43Mb L: 1306/1600 MS: 2 InsertByte-EraseBytes-
#5271559	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 74247 rss: 43Mb L: 1247/1600 MS: 4 InsertByte-InsertByte-InsertRepeatedBytes-EraseBytes-
#5327495	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 73992 rss: 43Mb L: 1194/1600 MS: 1 EraseBytes-
#6194084	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 73739 rss: 43Mb L: 221/1600 MS: 4 ChangeBit-EraseBytes-CrossOver-ChangeByte-
#6198710	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 73794 rss: 43Mb L: 193/1600 MS: 1 EraseBytes-
#6204604	REDUCE cov: 187 ft: 589 corp: 95/20Kb lim: 4096 exec/s: 73864 rss: 43Mb L: 1187/1600 MS: 4 ChangeBit-ChangeByte-CMP-EraseBytes- DE: "\000\000\000\000\000\000\000\004"-
#6297273	REDUCE cov: 187 ft: 590 corp: 96/21Kb lim: 4096 exec/s: 74085 rss: 43Mb L: 1344/1600 MS: 4 ChangeBit-PersAutoDict-ChangeBit-CrossOver- DE: "\001\000\000\000\000\000\000\037"-
#6307851	REDUCE cov: 187 ft: 590 corp: 96/21Kb lim: 4096 exec/s: 74210 rss: 43Mb L: 192/1600 MS: 3 EraseBytes-CopyPart-InsertByte-
#7907768	REDUCE cov: 187 ft: 592 corp: 97/21Kb lim: 4096 exec/s: 73220 rss: 43Mb L: 283/1600 MS: 2 InsertRepeatedBytes-CMP- DE: "\000\000\000\001\000\00095"-
#7977317	REDUCE cov: 187 ft: 592 corp: 97/21Kb lim: 4096 exec/s: 73186 rss: 43Mb L: 273/1600 MS: 4 InsertByte-InsertByte-EraseBytes-InsertRepeatedBytes-
#8039159	REDUCE cov: 187 ft: 592 corp: 97/21Kb lim: 4096 exec/s: 73083 rss: 43Mb L: 266/1600 MS: 2 InsertRepeatedBytes-EraseBytes-
#8063970	REDUCE cov: 187 ft: 592 corp: 97/21Kb lim: 4096 exec/s: 73308 rss: 43Mb L: 260/1600 MS: 1 EraseBytes-
#8102828	REDUCE cov: 187 ft: 592 corp: 97/21Kb lim: 4096 exec/s: 72998 rss: 43Mb L: 256/1600 MS: 3 ChangeBit-InsertRepeatedBytes-EraseBytes-
#8156021	REDUCE cov: 187 ft: 594 corp: 98/22Kb lim: 4096 exec/s: 73477 rss: 43Mb L: 352/1600 MS: 3 ChangeByte-CrossOver-CrossOver-
#8197070	REDUCE cov: 187 ft: 594 corp: 98/22Kb lim: 4096 exec/s: 73188 rss: 43Mb L: 301/1600 MS: 4 ChangeByte-ChangeByte-ChangeBinInt-EraseBytes-
#8208057	REDUCE cov: 187 ft: 594 corp: 98/22Kb lim: 4096 exec/s: 73286 rss: 43Mb L: 293/1600 MS: 2 EraseBytes-CrossOver-
#8272252	REDUCE cov: 187 ft: 594 corp: 98/22Kb lim: 4096 exec/s: 73205 rss: 43Mb L: 292/1600 MS: 5 ChangeByte-EraseBytes-ChangeASCIIInt-InsertByte-InsertRepeatedBytes-
#8303280	REDUCE cov: 187 ft: 594 corp: 98/22Kb lim: 4096 exec/s: 72835 rss: 43Mb L: 289/1600 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#8388608	pulse  cov: 187 ft: 594 corp: 98/22Kb lim: 4096 exec/s: 72944 rss: 43Mb
#8784205	DONE   cov: 187 ft: 594 corp: 98/22Kb lim: 4096 exec/s: 72596 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\001" # Uses: 18671
"\016\000\000\000\000\000\000\000" # Uses: 18438
"\001\000\000\000" # Uses: 18460
"7\000\000\000\000\000\000\000" # Uses: 18331
"\001\000" # Uses: 18406
"!\000\000\000\000\000\000\000" # Uses: 18425
"\000\002\000\000" # Uses: 18501
"\357\377\377\373" # Uses: 18369
"\001\000\000\000\000\000\000\000" # Uses: 18307
"\377\377" # Uses: 18409
"\000\000" # Uses: 18554
"\001$" # Uses: 18202
"\000\010" # Uses: 18525
"\004\000\000\000" # Uses: 18230
"\000\000\000\000\000\000\0007" # Uses: 18384
"\377\377),\242\314J\221" # Uses: 18337
"\377\377\377\377" # Uses: 18394
"\000\000\000\000\000\000\000\000" # Uses: 18239
"\000\000\000\000\000\000\000\011" # Uses: 18320
"\023\000\000\000\000\000\000\000" # Uses: 18561
"\001\000*,\261b)\264" # Uses: 18087
"\377\377\377\377\377\377\377\331" # Uses: 18536
"\377\377\377\377\377\377\3776" # Uses: 18436
"\377\377\377\377\377\377\377\037" # Uses: 18356
"\006\377\377\377\377\377\377\377" # Uses: 18424
"\010\000" # Uses: 18117
"\000\000\000\010" # Uses: 18307
"\001\000\000\000\000\000\000\037" # Uses: 18242
"\000\000\000\000" # Uses: 18252
"#\000" # Uses: 18495
"\334\000\000\000\000\000\000\000" # Uses: 18495
"\002\000" # Uses: 18160
"\000\000\000\000\000\000\000\010" # Uses: 18105
"\000\000\000\000\000\000\000X" # Uses: 18022
"\342\000\000\000\000\000\000\000" # Uses: 17671
"\377\377\377\377\377\377\377\377" # Uses: 17232
"\002\000\000\000\000\000\000\000" # Uses: 17246
"Fenu" # Uses: 17174
"\000\000\000\376" # Uses: 16837
"\000\000\000\003" # Uses: 16871
"\007\000\000\000\000\000\000\000" # Uses: 16618
"\006\000\000\000\000\000\000\000" # Uses: 14057
"\366\377\377\377" # Uses: 12050
"\000\000\000\000\000\000\000\004" # Uses: 5247
"\000\000\000\001\000\00095" # Uses: 1719
###### End of recommended dictionary. ######
Done 8784205 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.mAcick3cuT corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.hPeEEYhpiu corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 122
```
#6581160	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58240 rss: 42Mb L: 731/3731 MS: 1 EraseBytes-
#6613802	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58015 rss: 42Mb L: 1845/3731 MS: 2 ChangeBit-EraseBytes-
#6621544	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58083 rss: 42Mb L: 304/3731 MS: 2 ShuffleBytes-EraseBytes-
#6647470	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58311 rss: 42Mb L: 300/3731 MS: 1 EraseBytes-
#6720421	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 57934 rss: 42Mb L: 1291/3731 MS: 1 EraseBytes-
#6722664	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 57954 rss: 42Mb L: 914/3731 MS: 3 EraseBytes-ChangeBit-CrossOver-
#6765176	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58320 rss: 42Mb L: 270/3731 MS: 2 InsertByte-EraseBytes-
#6768067	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58345 rss: 42Mb L: 136/3731 MS: 1 EraseBytes-
#6776296	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 57917 rss: 42Mb L: 438/3731 MS: 4 CopyPart-ShuffleBytes-ChangeByte-EraseBytes-
#6807231	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58181 rss: 42Mb L: 3587/3587 MS: 5 ChangeBinInt-ShuffleBytes-EraseBytes-CopyPart-CopyPart-
#6827422	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58354 rss: 42Mb L: 412/3587 MS: 1 EraseBytes-
#6845095	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58009 rss: 42Mb L: 674/3587 MS: 3 CrossOver-InsertByte-EraseBytes-
#6851446	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58063 rss: 42Mb L: 153/3587 MS: 1 EraseBytes-
#6883237	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58332 rss: 42Mb L: 778/3587 MS: 1 EraseBytes-
#6885600	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58352 rss: 42Mb L: 264/3587 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#7004812	REDUCE cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 58373 rss: 42Mb L: 135/3587 MS: 2 ChangeBinInt-EraseBytes-
#7013362	DONE   cov: 435 ft: 694 corp: 134/24Kb lim: 4096 exec/s: 57961 rss: 42Mb
###### Recommended dictionary. ######
"\026\000\000\000\000\000\000\000" # Uses: 12669
"0\024\006\012+\006" # Uses: 13100
"\001\000\000\000\000\000\000\034" # Uses: 12865
"\000\000\000\000\000\000\000\010" # Uses: 12846
"0.0.0.0.0.0.0.8" # Uses: 11606
"\004\000\000\000" # Uses: 13476
"\001\000\000\000\000\000\000\"" # Uses: 12651
"F\000\000\000\000\000\000\000" # Uses: 12764
"\000\000\000\376" # Uses: 13423
"\"\000\000\000\000\000\000\000" # Uses: 12706
"\016\000\000\000\000\000\000\000" # Uses: 12625
"\201\000\000\000" # Uses: 13160
"\010\000\000\000\000\000\000\000" # Uses: 12455
"\001\000" # Uses: 13673
"114816.0" # Uses: 12514
"h\001" # Uses: 13605
"0.42.2.3.4" # Uses: 12182
"\177\000" # Uses: 13091
"\001\033" # Uses: 13131
"\003\177" # Uses: 12861
"\024\002\000\000" # Uses: 12582
"\3773" # Uses: 12949
"\376\377\377\377\377\377\377\377" # Uses: 11725
"\377\177" # Uses: 12646
"\001\000\000\000\000\000\000\036" # Uses: 11820
"127.16257.34.26.34.34.34.15368.0.0.0.0.115.115.115.15374.115.115" # Uses: 8002
"41.6.2097042.8.5.16261.2097151" # Uses: 8911
"\000\000\000\005" # Uses: 11489
"\212\000\000\000\000\000\000\000" # Uses: 11029
"F\011\000\000\000\000\000\000" # Uses: 10928
"\377\377\377\377\377\377\377\012" # Uses: 10431
"\377\377\377\377\377\377\016\354" # Uses: 9990
"\377\377\377\377\377\377\377\377" # Uses: 10402
"\000\014" # Uses: 10618
"\371\377\377\377" # Uses: 10343
"\000\265" # Uses: 10161
"\377\377\377\377\377\377\377&" # Uses: 9553
"\000\000\000\000\000\000\000\001" # Uses: 9292
"\346\000" # Uses: 9932
"\345\377\377\377" # Uses: 9359
"\003\000\000\000\000\000\000\000" # Uses: 9051
"\001\000\000\000\000\000\000\000" # Uses: 8893
"\014+2097111.1982336.4226247819263.43961674628" # Uses: 6580
"61.16.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0." # Uses: 6287
"\000\000\000\000\000\000\000\002" # Uses: 8975
"\000\000\000\001" # Uses: 9345
"\001\012" # Uses: 9358
"\0043333333" # Uses: 8346
"\002\000\000\000\000\000\000\000" # Uses: 8326
"\377\011" # Uses: 7728
"5\000" # Uses: 7489
"\000\000\000\000\000\000\000\000" # Uses: 6671
"\377\377\377\001" # Uses: 6785
"\377\017" # Uses: 5988
"\377\377\377\250" # Uses: 5121
"\020\000\000\000" # Uses: 4896
"\266\011\000\000\000\000\000\000" # Uses: 4019
"\006\000\000\000" # Uses: 4048
"\012\000" # Uses: 4078
"\001\000\000\000\000\000\000\025" # Uses: 3792
###### End of recommended dictionary. ######
Done 7013362 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.hPeEEYhpiu corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.rlXzfMb2lo corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\200" # Uses: 39576
"ca,i\231orn0\"" # Uses: 39232
"u)" # Uses: 39070
"U\004\006" # Uses: 39314
"\252\004\010" # Uses: 38802
"\377\377\377\377\377\377\377\036" # Uses: 38536
"==" # Uses: 38491
"\024\000\000\000\000\000\000\000" # Uses: 38703
"\001\000\000\000\000\000\000\012" # Uses: 38432
"\000\000\000\000\000\000\000\031" # Uses: 38224
"U\004\002" # Uses: 38561
"U\015\006" # Uses: 38135
"\000\000\000\000\000\000\000)" # Uses: 38160
"bo" # Uses: 37986
"\377\377\377\177" # Uses: 37658
"?\000\000\025" # Uses: 37874
"ca,yforj \"" # Uses: 37658
"\031\000\000\000\000\000\000\000" # Uses: 37384
"$\000\000\000\000\000\000\000" # Uses: 37607
"ca,if\343\343\343\343\343" # Uses: 37089
"/\000\000\000\000\000\000\000" # Uses: 36943
"\001\023" # Uses: 37205
"\205\000\000\000\000\000\000\000" # Uses: 36967
"\025\002\000\000\000\000\000\000" # Uses: 36367
"bsofU" # Uses: 37028
"\007\000" # Uses: 36403
"\002\000\000\000\000\000\000\000" # Uses: 36076
"\021\000" # Uses: 36207
"(\000\000\000\000\000\000\000" # Uses: 35616
"\001\000\000\000\000\000\000\004" # Uses: 35766
"\000\000\000\265" # Uses: 35656
"\022\000\000\000" # Uses: 36087
"E\004\006" # Uses: 35575
" \000\000\020" # Uses: 35549
"\377\377\377\377\377\377\000\246" # Uses: 35340
"\000\000\000" # Uses: 35541
"\002\000\000\200" # Uses: 34854
"=x=" # Uses: 35227
"\241\001\000\000\000\000\000\000" # Uses: 34622
"\003\000\000\000" # Uses: 33955
"\035\000\000\000\000\000\000\000" # Uses: 33789
"\001\000\000\002" # Uses: 33334
"U\004\016" # Uses: 33576
"ca,yfo\216\225\337\340" # Uses: 33361
"@\000\000\016" # Uses: 33302
"\000\000\000\000\000\000\000\027" # Uses: 32561
"[\"" # Uses: 32227
"P\000\000\000\000\000\000\000" # Uses: 30718
"2\000\000\000\000\000\000\000" # Uses: 30475
"=a" # Uses: 30272
"jp" # Uses: 30200
"\022\000" # Uses: 29688
"\213\002\000\000\000\000\000\000" # Uses: 29434
"uz" # Uses: 28477
"\003\000\000\240" # Uses: 28117
"noAa==" # Uses: 27900
"\376\377\377\377\377\377\377\377" # Uses: 27499
"\035\000\000\000" # Uses: 26069
"\000\000\000\334" # Uses: 23669
"\002T" # Uses: 23932
"\230\377\037\300" # Uses: 23047
"\376\377\377\377" # Uses: 23387
"US" # Uses: 21520
"u=" # Uses: 19977
"#=" # Uses: 19763
"\000\000\375\320" # Uses: 19330
"\030\000\000`" # Uses: 14363
"\001\000\000\000\000\000\000\350" # Uses: 13629
"U\007\010" # Uses: 13296
"ZS" # Uses: 13322
"\375\320" # Uses: 12364
"us" # Uses: 12202
"\027\000\000@" # Uses: 12138
"\377\376" # Uses: 10974
"\034\000\000\000\000\000\000\000" # Uses: 8486
"\003\000\000\000\000\000\000\000" # Uses: 6177
"\017\000\000\000" # Uses: 4990
"\377\377\377\023" # Uses: 3304
###### End of recommended dictionary. ######
Done 54697956 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.rlXzfMb2lo corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.gqB1VYyHeI corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#35949442	NEW    cov: 734 ft: 1920 corp: 666/111Kb lim: 4580 exec/s: 399438 rss: 42Mb L: 955/955 MS: 5 ChangeBinInt-ChangeASCIIInt-ChangeBinInt-CrossOver-CrossOver-
#36749492	NEW    cov: 734 ft: 1921 corp: 667/112Kb lim: 4580 exec/s: 395155 rss: 42Mb L: 955/955 MS: 5 CopyPart-CrossOver-ChangeBinInt-ChangeByte-CrossOver-
#37274090	REDUCE cov: 734 ft: 1921 corp: 667/112Kb lim: 4580 exec/s: 392358 rss: 42Mb L: 122/955 MS: 3 ChangeBit-EraseBytes-CMP- DE: "c\000\000\000\000\000\000\000"-
#37418177	REDUCE cov: 734 ft: 1921 corp: 667/112Kb lim: 4580 exec/s: 389772 rss: 42Mb L: 122/955 MS: 2 PersAutoDict-EraseBytes- DE: "c\000\000\000\000\000\000\000"-
#37590985	NEW    cov: 734 ft: 1922 corp: 668/113Kb lim: 4580 exec/s: 391572 rss: 42Mb L: 955/955 MS: 3 ChangeByte-ChangeBinInt-CopyPart-
#38981836	REDUCE cov: 734 ft: 1922 corp: 668/113Kb lim: 4580 exec/s: 382174 rss: 42Mb L: 154/955 MS: 1 EraseBytes-
#39182148	REDUCE cov: 734 ft: 1922 corp: 668/113Kb lim: 4580 exec/s: 380409 rss: 42Mb L: 134/955 MS: 2 EraseBytes-PersAutoDict- DE: "o\000\000\000\000\000\000\000"-
#39505816	REDUCE cov: 734 ft: 1923 corp: 669/113Kb lim: 4580 exec/s: 379863 rss: 42Mb L: 512/955 MS: 3 CrossOver-ChangeBinInt-CopyPart-
#39509494	NEW    cov: 734 ft: 1924 corp: 670/114Kb lim: 4580 exec/s: 379898 rss: 42Mb L: 512/955 MS: 3 ChangeByte-ChangeBinInt-ChangeBinInt-
#40044781	NEW    cov: 734 ft: 1925 corp: 671/114Kb lim: 4580 exec/s: 374250 rss: 42Mb L: 955/955 MS: 2 CopyPart-CopyPart-
#40937372	REDUCE cov: 734 ft: 1925 corp: 671/114Kb lim: 4580 exec/s: 372157 rss: 42Mb L: 153/955 MS: 1 EraseBytes-
#41054835	NEW    cov: 734 ft: 1926 corp: 672/115Kb lim: 4580 exec/s: 369863 rss: 42Mb L: 955/955 MS: 3 ChangeByte-CrossOver-CrossOver-
#41075653	NEW    cov: 734 ft: 1928 corp: 673/116Kb lim: 4580 exec/s: 370050 rss: 42Mb L: 516/955 MS: 3 CopyPart-CopyPart-ChangeBit-
#41307447	REDUCE cov: 734 ft: 1928 corp: 673/116Kb lim: 4580 exec/s: 368816 rss: 42Mb L: 122/955 MS: 4 PersAutoDict-ChangeASCIIInt-EraseBytes-CopyPart- DE: "c\000\000\000\000\000\000\000"-
#42060778	NEW    cov: 734 ft: 1929 corp: 674/117Kb lim: 4580 exec/s: 365745 rss: 42Mb L: 955/955 MS: 1 CopyPart-
#42159999	REDUCE cov: 734 ft: 1932 corp: 675/117Kb lim: 4580 exec/s: 366608 rss: 42Mb L: 280/955 MS: 1 PersAutoDict- DE: "\004\000\000\000\000\000\000\000"-
#42186218	REDUCE cov: 734 ft: 1932 corp: 675/117Kb lim: 4580 exec/s: 366836 rss: 42Mb L: 109/955 MS: 4 ShuffleBytes-ShuffleBytes-EraseBytes-CMP- DE: "V\000\000\000\000\000\000\000"-
#42481371	NEW    cov: 734 ft: 1933 corp: 676/118Kb lim: 4580 exec/s: 363088 rss: 42Mb L: 955/955 MS: 3 ChangeASCIIInt-CrossOver-CrossOver-
#43444906	DONE   cov: 734 ft: 1933 corp: 676/118Kb lim: 4580 exec/s: 359048 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\377" # Uses: 105301
"\021\000A\377" # Uses: 85069
"{\000\000\000\000\000\000\000" # Uses: 82671
"\376\377\377C" # Uses: 82636
"\002\000\000\000\000\000\000\000" # Uses: 83010
"PNC\264" # Uses: 83191
")(;A" # Uses: 83437
"B@\000\221" # Uses: 83405
"3444" # Uses: 83109
"\003\000\000\000\000\000\000\000" # Uses: 82697
"\000\000\000\000\000\000\000:" # Uses: 82327
"\001\000\000\000\000\000\000\360" # Uses: 83019
"W$NP" # Uses: 83485
"3\000\000\000\000\000\000\000" # Uses: 82826
"\000\000\000\000\000\000\001\005" # Uses: 82914
"p\000\000\000\000\000\000\000" # Uses: 82621
"WCH!" # Uses: 82950
"\004\000\000\000\000\000\000\000" # Uses: 83138
"\376\377\377\377\377\377\377\377" # Uses: 82641
"\001\000\000\000\000\000\000\017" # Uses: 81875
"\002\000\000\000" # Uses: 81976
"!\000\000\000\000\000\000\000" # Uses: 81222
"\001\000\000\002" # Uses: 81643
"SCNP" # Uses: 81741
"\011\000\000\000\000\000\000\000" # Uses: 81181
"\000\261\275\372" # Uses: 81162
"\377\377\377\377\377\377\377\033" # Uses: 80956
"\000\000\000\000\000\000\000\000" # Uses: 80456
".CN)" # Uses: 80792
"\000\000\000\000-\000\000!" # Uses: 79759
"PNCA" # Uses: 80167
",C\377\377" # Uses: 79587
"<CNP" # Uses: 79512
"+ACN" # Uses: 79047
"\000\000\000\000\000\000\000\001" # Uses: 79325
"MCA]" # Uses: 78772
"\000\000\000\000\000\000\000r" # Uses: 77372
"\005\000\000\000\000\000\000\000" # Uses: 74128
"\346\000\000\000\000\000\000\000" # Uses: 69098
"MCAT" # Uses: 64533
"\031\000\000\000\000\000\000\000" # Uses: 63820
"\312\000\000\000\000\000\000\000" # Uses: 58823
"ONCA" # Uses: 59006
"/\000\000\000\000\000\000\000" # Uses: 57141
"\000\000\000\000\000\000\000\010" # Uses: 57046
"\377\377\377\377\377\377\377\002" # Uses: 52703
"o\000\000\000\000\000\000\000" # Uses: 47435
"\355\001\000\000\000\000\000\000" # Uses: 33991
">\000\000\000\000\000\000\000" # Uses: 33540
"\244\003\000\000\000\000\000\000" # Uses: 31120
"QNCA" # Uses: 29165
"\336\001\000\000\000\000\000\000" # Uses: 27870
"\274\000\000\000\000\000\000\000" # Uses: 25872
"\000\000\000\000\000\000\002+" # Uses: 25265
"QNCf" # Uses: 23442
"\000\000\000\000\000\000\000." # Uses: 22706
"c\000\000\000\000\000\000\000" # Uses: 9868
"V\000\000\000\000\000\000\000" # Uses: 1960
###### End of recommended dictionary. ######
Done 43444906 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.gqB1VYyHeI corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.BtOwTJd5XL corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
".\000\000\000\000\000\000\000" # Uses: 4755
"\007\000\000\000\000\000\000\000" # Uses: 4562
"\265\000\000\000\000\000\000\000" # Uses: 4728
"\377\001\000\000\000\000\000\000" # Uses: 4707
"\000\000\000\000\000\000\000\017" # Uses: 4652
"\000\000\000\000\000\000\000<" # Uses: 4672
"\001\000\000\000\000\000\000\005" # Uses: 4469
"\035\000\000\000\000\000\000\000" # Uses: 4566
"\004\000\000\000" # Uses: 4469
"\001\000\000\000\000\000\000\024" # Uses: 4582
"\000\000\000\000\000\000\000\033" # Uses: 4477
"\377\377\377\377\377\377\377," # Uses: 4405
"\377\377\377\377\377\377\377\013" # Uses: 4378
"\377\377\377\377\377\377\377\014" # Uses: 4346
"-\000\000\000\000\000\000\000" # Uses: 4394
"\000\000\000\000\000\000\000w" # Uses: 4360
"@\000\000\000\000\000\000\000" # Uses: 4355
"\003\000\000\000\000\000\000\000" # Uses: 4242
"\001\000\000\000\000\000\000\007" # Uses: 4130
"\377\377\377\377\377\377\377\020" # Uses: 4245
"\000\000\000\000\000\000\000\004" # Uses: 4229
"\001\000\000\000\000\000\000@" # Uses: 4090
",\000\000\000\000\000\000\000" # Uses: 4126
"]\000\000\000\000\000\000\000" # Uses: 4176
"VUUUUUUU" # Uses: 4088
"q\000\000\000\000\000\000\000" # Uses: 4014
"X\000\000\000\000\000\000\000" # Uses: 3912
"\370\377\377\377\377\377\377\177" # Uses: 4071
"U\000\000\000\000\000\000\000" # Uses: 4125
"\201\000\000\000\000\000\000\000" # Uses: 3947
"\305\000\000\000\000\000\000\000" # Uses: 3799
"\016\000\000\000\000\000\000\000" # Uses: 3915
"\001\000\000\000\000\000\000\034" # Uses: 3838
"\002\000\000\000" # Uses: 3857
"\000\000\000\000\000\000\000\015" # Uses: 3749
"\001\000\000\000\000\000\000K" # Uses: 3815
"\000\000\000\000\000\000\000\014" # Uses: 3881
"\351\000\000\000\000\000\000\000" # Uses: 3697
"\377\377\377\377\377\010\032\234" # Uses: 3749
"\000\000\000\000\000\000\000\224" # Uses: 3669
"\252\252\252\252\252\252\252*" # Uses: 3583
"\001\000\000\000\000\000\000\010" # Uses: 3663
"\377\377\377\377\377\377\377R" # Uses: 3546
"\030\000\000\000\000\000\000\000" # Uses: 3534
"\000\000\000\003" # Uses: 3379
"7\000\000\000\000\000\000\000" # Uses: 3318
"\003\000" # Uses: 3182
"\001\000\000\000\000\000\000\230" # Uses: 3179
"\377\377\377\377\377\377\377\017" # Uses: 3118
"\001\000\000\000\000\000\000/" # Uses: 3062
"\001\000\000\000\000\000\000\036" # Uses: 3014
"\000\000\000\000\000\000\000/" # Uses: 2974
"\000\000\000\000\000\000\000 " # Uses: 2862
"\001\000\000\000\000\000\000G" # Uses: 2918
"\026\000\000\000\000\000\000\000" # Uses: 2731
"\226\001\000\000\000\000\000\000" # Uses: 2761
"\377\377\377\377\377\377\377&" # Uses: 2767
"\000\000\000\000\000\000\000\007" # Uses: 2779
"\001\000\000\000\000\000\000v" # Uses: 2785
"\224\000\000\000\000\000\000\000" # Uses: 2639
"\001\000\000\000\000\000\0008" # Uses: 2621
"\377\000\000\000\000\000\000\000" # Uses: 2587
"UUUUUUUU" # Uses: 2425
"\000\000\000\000\000\000@\000" # Uses: 2431
"\377\377\377\377\377\377\377?" # Uses: 2380
"\000\000\000\000\000\000\0008" # Uses: 2296
"\003\000\000\000" # Uses: 2076
"\000\000\000\000\000\000\002\000" # Uses: 2023
"\377\377\377\377\377\377\377t" # Uses: 1840
"\001\000\000\000\000\000\000\021" # Uses: 1317
"\377\377\377\377\377\377\006\255" # Uses: 1024
"\004\377\377\377\377\377\377\377" # Uses: 780
"\377\377\377\377\377\377\377\006" # Uses: 813
"\325\000\000\000\000\000\000\000" # Uses: 773
"\377\002" # Uses: 452
"\000\000\000\000\000\000\000\273" # Uses: 183
"\377\377\377\377\377\377\377a" # Uses: 181
"9\000\000\000\000\000\000\000" # Uses: 77
###### End of recommended dictionary. ######
Done 11452398 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.BtOwTJd5XL corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.TTV6Owi5Sv corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\001\023" # Uses: 3568
"\001\000\000\004" # Uses: 3693
"\351\001\000\000\000\000\000\000" # Uses: 3659
"\177\000\000\000" # Uses: 3607
"\030\000" # Uses: 3591
"D\233\034[1\306\351\231\015fR>I\303\367s\300$\031\012" # Uses: 3583
"\377\377\377\377\377\377\377\023" # Uses: 3443
"\001\252\252\252\252\252\252\252" # Uses: 3403
"\377\377\377\377\377\377\000l" # Uses: 3432
"\014\000\000\000\000\000\000\000" # Uses: 3456
"\004\000\000\000\000\000\000\000" # Uses: 3358
"\377\377\377\377\377\377\377\001" # Uses: 3282
"\001\004" # Uses: 3270
"\002\271" # Uses: 3340
"\377\377\377\377\377\377\002\201" # Uses: 3253
"\001\000\000\000\000\000\001\\" # Uses: 3277
"\000\027" # Uses: 3238
"\000\017" # Uses: 3192
"\001\000\000\000\000\000\010v" # Uses: 3190
"\026\000" # Uses: 3038
"~\377\377\377\377\377\377\377" # Uses: 3135
"\377\377\377\377\377\377\377," # Uses: 3051
"\377\377\374\320" # Uses: 3136
"\377\177" # Uses: 3077
"&\016\000\000\000\000\000\000" # Uses: 3036
"A\000\000\000\000\000\000\000" # Uses: 3034
"0!0\011\006\005+\016\003\002\032\005\000\004\024~L\015\202/\325\304[+\265?\356\300K\222CT\226-\255" # Uses: 2830
"\275\001" # Uses: 2825
"\256\001" # Uses: 2955
"\000\000\000\000\000\000\000\004" # Uses: 2798
"\254\002" # Uses: 2883
"test intermediate ca" # Uses: 2750
"\021\000\000\000\000\000\000\000" # Uses: 2621
"\001\000\000\000\000\000\001\021" # Uses: 2550
"\001\000\000\000\000\000\000Y" # Uses: 2661
"A\007\000\000\000\000\000\000" # Uses: 2585
"\216\006\000\000\000\000\000\000" # Uses: 2609
"\375\320" # Uses: 2574
"\315\001" # Uses: 2465
"\001\003" # Uses: 2437
"4\\\262\213\035\214\335l\277\370\365\314\364e!\370z\215\363\221" # Uses: 2155
"\310\002\000\000\000\000\000\000" # Uses: 2157
"\004\004\000\000\000\000\000\000" # Uses: 2248
"\377\377\377\377\377\377\377H" # Uses: 2059
"\001\000\001\010" # Uses: 2023
"\276\000" # Uses: 1888
"\000\000\000\000\000\000\001\022" # Uses: 1841
"*\000\000\000\000\000\000\000" # Uses: 1643
"\231\000" # Uses: 1591
"\027\000" # Uses: 1543
"I\265\275\237\027>\267*\233\216\247\036m\204?{\245\300\337\351" # Uses: 1436
"\022\000\000\000\000\000\000\000" # Uses: 1400
"\377\227" # Uses: 1432
"\000\000\000\000\000\000\001\226" # Uses: 1401
"\000\000\000\357" # Uses: 1357
"\201\011\000\000\000\000\000\000" # Uses: 1386
"=\302\234E\014\344\232\277\276\212\013\276\004S\032\231\267\322\242\307" # Uses: 1363
"\376\377\377\356" # Uses: 1104
"\017\001" # Uses: 1132
"\001\000\000\000\000\000\012p" # Uses: 1028
"\002\000\000\000" # Uses: 970
"\177\005\000\000" # Uses: 905
"\005\000\000\000" # Uses: 918
"\000\000\000\200" # Uses: 693
"\030\000\000\000" # Uses: 691
"\002N" # Uses: 599
"0!0\011\006\005+\016\003\002\032\005\000\004\024\341\337\274H\031\342l\317E\002\036\354a\245\037\216\336\251N\344" # Uses: 619
"z\000\000\000\000\000\000\000" # Uses: 681
"\3329\243\356^kK\0152U\277\357\225`\030\220\257\330\007\011" # Uses: 636
"\024\000\000\000" # Uses: 529
"\012\000\000\000" # Uses: 474
"\227\001\000\000\000\000\000\000" # Uses: 418
"\001\000\000\340" # Uses: 308
"\377\377\377\377\377\377\001u" # Uses: 265
"e\005\000\000\000\000\000\000" # Uses: 222
"\377\002" # Uses: 191
"\000\000\000\000\000\000\000\022" # Uses: 184
"\001\015" # Uses: 128
###### End of recommended dictionary. ######
Done 12774149 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.TTV6Owi5Sv corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.Na9boiDCo8 corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\377\377\377\377\377\377\377\007" # Uses: 23382
"C\000\000\000\000\000\000\000" # Uses: 23245
"\001\000\000\000\000\000\000\035" # Uses: 23296
"<\035\023" # Uses: 23626
":\000\000\000\000\000\000\000" # Uses: 23296
"U\035#" # Uses: 23689
"\000*" # Uses: 23667
"U\035 " # Uses: 23565
"\377\377\377\377\377\377\377\030" # Uses: 23013
"\377\377\377\377\377\377\377\377" # Uses: 23553
"U\035\021" # Uses: 24025
"\377\017" # Uses: 23822
"U\035\017" # Uses: 23582
"\002\000\000\000" # Uses: 23476
"*\206H\206\367\015\001\011" # Uses: 23187
"\000\000\000\027" # Uses: 23644
"/\000\000\000\000\000\000\000" # Uses: 23251
"A\000\000\012" # Uses: 23462
"\027\000\000\000\000\000\000\000" # Uses: 23162
"\200\000\000\010" # Uses: 23344
"\000\000\000\000\000\000\000\004" # Uses: 23078
"\017\000\000\000\000\000\000\000" # Uses: 23363
"\200\000\000\002" # Uses: 23578
"\000\000\000\000\000\000\002s" # Uses: 23170
"U\035\006" # Uses: 23862
"\010\000\000\000\000\000\000\000" # Uses: 23463
"\001\000\000\004" # Uses: 23460
"\000\002" # Uses: 23765
"U\035\023" # Uses: 23689
"\201\001\000\000\000\000\000\000" # Uses: 23137
"\000\000\000\000\000\000\0109" # Uses: 23077
"\237\000\000\003" # Uses: 23362
"\001\000\000\000\000\000\000\"" # Uses: 23100
"\201\000\000\006" # Uses: 23468
"\372\377\377\377" # Uses: 23236
"\002\000\000\200" # Uses: 23207
"\313\000\000\000" # Uses: 23034
"\011\000\000\000\000\000\000\000" # Uses: 22787
"\017\000\000 " # Uses: 23347
"\026\366\356\033\000\000\000\000" # Uses: 22824
"1\000\000\000\000\000\000\000" # Uses: 23003
"\020\000\000\000\000\000\000\000" # Uses: 22620
"\341\000\000\033" # Uses: 22942
"'\035%" # Uses: 22965
"{\001" # Uses: 22605
"\000\000\000\000\000\000\001B" # Uses: 22256
"\000\000\000\000\000\000\000\200" # Uses: 22029
")\000\000\000" # Uses: 22363
"\000\000\000\377" # Uses: 22479
"\011\276" # Uses: 22338
"\0029" # Uses: 22083
"\001\000\002\326" # Uses: 21792
"\006\000\000 " # Uses: 21651
"\373\377\377\377" # Uses: 21738
"W\035\004" # Uses: 21755
"\201\000" # Uses: 21657
"\000\000\000\000\000\000\004C" # Uses: 21113
"\001\000" # Uses: 21261
"U\035\016" # Uses: 21399
"\000\000\000\000" # Uses: 20250
"\000\000\000\000\000\000\0002" # Uses: 19962
"\006\000\000\200" # Uses: 18961
"\000\000" # Uses: 18887
"U\035\022" # Uses: 17790
"\204\000" # Uses: 17696
"\021\000\000 " # Uses: 17155
"\001\000\000\237" # Uses: 16975
"\037\000\000\016" # Uses: 16590
"\001\027" # Uses: 16244
"\000\200" # Uses: 15792
"\374\377\377\377" # Uses: 13568
"\001\000\000\000" # Uses: 12798
"\005\000\000\000" # Uses: 12473
"\003\000\000\000" # Uses: 11667
"\235\000" # Uses: 8090
")\002\000\000\000\000\000\000" # Uses: 7413
"\241\000\000\000" # Uses: 7488
"UA%" # Uses: 3147
###### End of recommended dictionary. ######
Done 26995720 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.Na9boiDCo8 corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.uITXsbItcw corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000" # Uses: 19395
"\000\000\000\000\000\000\000\002" # Uses: 19265
"\177\000" # Uses: 19096
"\376\377\377\377" # Uses: 19202
"\201\000\000\000" # Uses: 19318
"\001\000\000\000\000\000\000\000" # Uses: 19302
"\000\000" # Uses: 19700
"\001\000\000\000\000\000\000\020" # Uses: 19188
"\020\000" # Uses: 19371
"\022\000\000 " # Uses: 19414
"\000R" # Uses: 19100
"\377\377" # Uses: 19245
"\377\377\377\377\377\377\377\004" # Uses: 19248
"\013\000\000\000" # Uses: 19092
"\001\000\377\376" # Uses: 19314
"\375\320" # Uses: 19304
"\026\000\000\000" # Uses: 19301
"\377\377\377\275" # Uses: 19437
"\377\376" # Uses: 19347
"\037\000\000\021" # Uses: 19298
"\345\000\000\000\000\000\000\000" # Uses: 19345
"1\001\000\000\000\000\000\000" # Uses: 19150
"\377\377\377\377\377\377\377\221" # Uses: 19163
"\377\377\377\020" # Uses: 19326
"\377\377\377\022" # Uses: 19311
"\000\000\000\000\000\000\000\003" # Uses: 19033
"\000\000\000\000\000\000\000\000" # Uses: 19080
"\024\000\000\000" # Uses: 19049
"\001y" # Uses: 19073
"\030\000\000\000\000\000\000\000" # Uses: 19238
"\026\000" # Uses: 19270
"\002\000\000\000\000\000\000\000" # Uses: 18765
"\376\377\000\000" # Uses: 19083
"\275\001\000\000" # Uses: 19070
"\377\377\377\377\377\377\377\227" # Uses: 18917
"\001\000\000\000\000\000\001\217" # Uses: 18874
"\377\377\377\377\377\377\377\275" # Uses: 18701
"\200\000" # Uses: 18826
"\000\000\000\023" # Uses: 19037
"\001\000\375\320" # Uses: 18701
"\000\000\000\000\000\000\000\001" # Uses: 18789
"\033\000\000\000" # Uses: 18661
"\002\000" # Uses: 19098
"K\000\000\000\000\000\000\000" # Uses: 18785
"\034\000\000\000" # Uses: 18846
"\002\000\000\300" # Uses: 18905
"\377\377\377\377" # Uses: 18816
"\377\017" # Uses: 18999
" \000\000\021" # Uses: 18483
"\377\377\377\377\377\377\377\\" # Uses: 18519
"\001\000\000\000\000\000\000\200" # Uses: 18284
"\300\000\000\024" # Uses: 18483
"\000\000\000P" # Uses: 18141
"\377\377\374\320" # Uses: 17926
"\362\000\000\000\000\000\000\000" # Uses: 17760
"\377\377\377\377\377\377\377\315" # Uses: 17635
"\021\000\000 " # Uses: 17462
"\001\217" # Uses: 17566
"\001\200" # Uses: 17100
"\221\000\000\000\000\000\000\000" # Uses: 17388
"\021\000\000\000\000\000\000\000" # Uses: 17004
"\001\006" # Uses: 17300
"\001X" # Uses: 17234
"\377\377\000\000" # Uses: 17014
"\220\000\000\000\000\000\000\000" # Uses: 16986
"U\000" # Uses: 17067
"\0023333333" # Uses: 16298
"\000\000\000\000\000\000\000\022" # Uses: 15696
"\201\000" # Uses: 15381
"\037\000\000\020" # Uses: 14782
"\000\000\000\000\000\000\000\222" # Uses: 14342
"\367\377\377\377\377\377\377\177" # Uses: 13959
"\374\320" # Uses: 13800
"\375\377" # Uses: 11456
"\015\000\000\000\000\000\000\000" # Uses: 6761
"\035\000" # Uses: 6800
"\000\026" # Uses: 5395
"\001\000\000\200" # Uses: 2701
###### End of recommended dictionary. ######
Done 16694072 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.uITXsbItcw corpus/parse_name`
```

