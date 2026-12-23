# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: b21541c8bb866c25d8cb2505495e30cab960ee98
run: https://github.com/NDevTK/APIClient/actions/runs/51447172128 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 19
```
  Downloaded crossbeam-epoch v0.9.18
  Downloaded proc-macro2 v1.0.106
  Downloaded thiserror v2.0.18
  Downloaded serde_derive v1.0.228
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded unicode-ident v1.0.24
  Downloaded clap v4.6.1
  Downloaded getrandom v0.4.2
  Downloaded rayon-core v1.13.0
  Downloaded serde v1.0.228
  Downloaded memchr v2.8.0
  Downloaded indexmap v2.14.0
  Downloaded hashbrown v0.17.1
  Downloaded serde_json v1.0.150
  Downloaded clap_builder v4.6.0
  Downloaded rayon v1.12.0
  Downloaded winnow v1.0.3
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
   Compiling utf8parse v0.2.2
   Compiling zmij v1.0.21
   Compiling anstyle-parse v1.0.0
   Compiling crossbeam-epoch v0.9.18
   Compiling syn v2.0.117
   Compiling anstyle v1.0.14
   Compiling serde v1.0.228
   Compiling serde_json v1.0.150
   Compiling rustix v1.1.4
   Compiling rayon-core v1.13.0
   Compiling colorchoice v1.0.5
   Compiling thiserror v2.0.18
   Compiling camino v1.2.2
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle-query v1.1.5
   Compiling getrandom v0.4.2
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling clap_lex v1.1.0
   Compiling semver v1.0.28
   Compiling heck v0.5.0
   Compiling memchr v2.8.0
   Compiling current_platform v0.2.0
   Compiling itoa v1.0.18
   Compiling linux-raw-sys v0.12.1
   Compiling cfg-if v1.0.4
   Compiling strsim v0.11.1
   Compiling anyhow v1.0.102
   Compiling bitflags v2.11.1
   Compiling winnow v1.0.3
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling clap_builder v4.6.0
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling fastrand v2.4.1
   Compiling either v1.16.0
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling tempfile v3.27.0
   Compiling toml v1.1.2+spec-1.1.0
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 17.90s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.ouw6kY09Uc corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 207
```
"\377\377\377\377\377\377\377\030" # Uses: 203
"\010\000\000\000\000\000\000\000" # Uses: 198
"\001\004" # Uses: 227
"\012\000\000\000\000\000\000\000" # Uses: 215
"\377\377\377\377\377\000\002\036" # Uses: 211
"\001\001\000\000" # Uses: 243
"\001\007" # Uses: 199
"\320\002\000\000" # Uses: 209
"\001\000\001\000" # Uses: 214
"\001\000\000\000\000\000\000\010" # Uses: 206
"\001\000\000\000\000\000\001\000" # Uses: 173
"H\007\000\000\000\000\000\000" # Uses: 207
"\000 " # Uses: 212
"\001\000\000+" # Uses: 194
"\000\000\000\000\000\000\000\015" # Uses: 195
"\000\001" # Uses: 208
"\367\003\000\000\000\000\000\000" # Uses: 198
"\230\002\000\000\000\000\000\000" # Uses: 192
"\300\002\000\000\000\000\000\000" # Uses: 196
"\030\000\000\000\000\000\000\000" # Uses: 172
"\002\000\000\000" # Uses: 194
"\001\000\000\000\000\000WG" # Uses: 160
"\000\000\000\001" # Uses: 161
"\000\000\000\000\000\000\014\014" # Uses: 151
"\377\377\377\377\377\377\0038" # Uses: 144
"\000\000\000\000\000\000\000\021" # Uses: 156
"\377\377\001\320" # Uses: 149
"\377>\377\360" # Uses: 150
"\001\000\000\000\000\000\003\364" # Uses: 158
"\005\000" # Uses: 149
"\001\000\002\320" # Uses: 122
"\000\000\000\023" # Uses: 141
"\001\000\000$" # Uses: 133
"\000\000\000\000\000\000\000\201" # Uses: 116
"\000@\000\000" # Uses: 117
"X\000" # Uses: 139
"\377\377\011)" # Uses: 138
"\370\000" # Uses: 129
"\036\377\377\377\377\377\377\377" # Uses: 114
"\005\000\000\000" # Uses: 115
"\340\355" # Uses: 132
"\021\000\000\000" # Uses: 114
"\001\000\000\000\000\000\002n" # Uses: 105
"\001\000\000\000\000\000\017\324" # Uses: 118
"\377\377\377\377\377\377\377F" # Uses: 104
"\001\000\000\000\000\000\000\025" # Uses: 116
"J\000\000\000\000\000\000\000" # Uses: 129
"\376\377\377\377\377\377\377\371" # Uses: 105
"\377\000\000\000" # Uses: 108
"\321\002" # Uses: 97
"\323\001\000\000" # Uses: 98
"A\000\000\000\000\000\000\000" # Uses: 75
"\027\000" # Uses: 64
"\001\000\000\000\000\000\0006" # Uses: 81
"R\000\000\000\000\000\000\000" # Uses: 85
"\001\002" # Uses: 72
"\001\000\000\000\000\000\000\001" # Uses: 64
"\000\000\000)" # Uses: 61
"\020\000\000\000" # Uses: 64
"\377\010" # Uses: 55
"\000\000\000\000\000\000\000\001" # Uses: 49
"\001\000\000\002" # Uses: 58
"\377\377\002\371" # Uses: 60
"\001\017" # Uses: 61
"\337\377\377\377\377\377\377\377" # Uses: 54
"\377]" # Uses: 51
"\326\377\377\000\000\000\000\000" # Uses: 60
"\001\000\000\000\000\000\000\250" # Uses: 30
"\377\377\377\377\377\377\377\017" # Uses: 41
"\000\001\000\000\000\000\000\000" # Uses: 43
"\004\000\000\000" # Uses: 26
"I\000\000\000" # Uses: 17
"\377\377\377\377\377\377\377\011" # Uses: 25
"\001\336\334\274" # Uses: 17
"\000\000\000\000\000\000\000\256" # Uses: 18
"\000\000\000\311" # Uses: 8
"\317\002" # Uses: 9
"\000\005" # Uses: 1
###### End of recommended dictionary. ######
Done 400915 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.ouw6kY09Uc corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.NSejg9TXPZ corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\012" # Uses: 1882
"\001\000\000\000\000\000\000@" # Uses: 1823
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 S\363n\270Ly\240T\255\320\037\271\340E,xe\337\322%;\215\025m\201i\344\003>\333\252\373" # Uses: 1844
"\377\377\377\377\377\377\377\005" # Uses: 1850
"\377\377\377\013" # Uses: 1851
"\377\023" # Uses: 1932
"%\000\000\000" # Uses: 1843
"\021\000\000 " # Uses: 1779
"1\0250\023\006\003U\004\003\014\014interm" # Uses: 1771
"\001\000\000\000\000\000\015\377" # Uses: 1663
"\000\000\000\000\000\000\003\244" # Uses: 1728
"P\035\017" # Uses: 1666
"\000\000\000\000\000\000\001&" # Uses: 1633
"\001\000\000\000\000\000\001\023" # Uses: 1593
"\011\001" # Uses: 1663
"\001\006" # Uses: 1612
"\001\013" # Uses: 1595
"\001\313" # Uses: 1518
"\000\003" # Uses: 1499
"\377\377\377\374" # Uses: 1402
"\001\023" # Uses: 1414
"\000\033" # Uses: 1350
"\377\377\377\372" # Uses: 1449
"\375\377\377\377" # Uses: 1382
"\001\000\000\000\000\000\000\001" # Uses: 1280
"\012\000\000\000\000\000\000\000" # Uses: 1374
"M\035)" # Uses: 1389
"\374\377\377\377" # Uses: 1311
"\376\377\377\374" # Uses: 1321
"\001\000\000\000" # Uses: 1287
"?\000\000\013" # Uses: 1285
"\377&" # Uses: 1238
"Q\035\016" # Uses: 1218
"\014\000\000\340" # Uses: 1250
"\000\000\000\365" # Uses: 1211
"\006\000\000\000" # Uses: 1157
"\011\000\000\000\000\000\000\000" # Uses: 1149
"\000\000\000\000\000\000\000\021" # Uses: 1100
"\000\000\000\374" # Uses: 1081
"\346\007\000\000\000\000\000\000" # Uses: 986
"\000\000\000\000\000\000\000@" # Uses: 991
"\000\000\000\371" # Uses: 924
"\000\021" # Uses: 987
"N\035#" # Uses: 917
"\377\011" # Uses: 952
"\001\000\000\000\000\000\003\220" # Uses: 950
"\373\377\377\377" # Uses: 866
"\007\000" # Uses: 849
"\001\000\000\000\000\000\000\013" # Uses: 837
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \237\011m\257\003\364\354\033\346\327\277g\363\354\204\213\240\257\016\356e\362\033\240\"\227\220\345\023fm[" # Uses: 821
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004  y?\346Z\245\000&\"\344D\213Dz\345\202\337\325\202G\304\345V\257;n\356\035,.6\323" # Uses: 747
"u\002" # Uses: 744
"\032\000\000\000\000\000\000\000" # Uses: 753
"\020\000\000\000" # Uses: 750
"\000\000\000\000" # Uses: 743
"\371\377\377\377" # Uses: 716
"\000\000\000\000\000\000\000^" # Uses: 709
"\007\377\377\377\377\377\377\377" # Uses: 667
"\000\000\000\327" # Uses: 624
" \000\000\020" # Uses: 482
"\377\377\377\377\377\377\006\346" # Uses: 480
"\372\377\377\377" # Uses: 486
"\377\377\377\377\377\377\377\007" # Uses: 428
"+\000\000\000" # Uses: 381
"\356\222H\256\206\254h\344\236\301=\324L5\262\337\212]\377\214" # Uses: 356
"\000\000\000\020" # Uses: 317
"\000\000\000\001" # Uses: 290
"\377\377\377\377" # Uses: 255
"\007\000\000\000\000\000\000\000" # Uses: 229
"\003\000\000\000" # Uses: 243
"\001\252\252\252\252\252\252\252" # Uses: 218
"\005\000" # Uses: 207
"\377\377\377\377\377\377\001\214" # Uses: 209
"\317\003\000\000\000\000\000\000" # Uses: 171
"\201\000\000\000" # Uses: 144
"\326\377\377\377" # Uses: 57
"\000\000\000\000\000\000\365\020" # Uses: 22
"0\015\206\367*\011\006H\015\206\001\001\013\005\000" # Uses: 4
###### End of recommended dictionary. ######
Done 4175657 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.NSejg9TXPZ corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.ynJ9ZXKy3t corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#53162027	REDUCE cov: 441 ft: 928 corp: 248/11920b lim: 4096 exec/s: 501528 rss: 43Mb L: 15/140 MS: 1 EraseBytes-
#53214198	REDUCE cov: 441 ft: 928 corp: 248/11919b lim: 4096 exec/s: 502020 rss: 43Mb L: 9/140 MS: 1 EraseBytes-
#57250577	REDUCE cov: 441 ft: 928 corp: 248/11918b lim: 4096 exec/s: 502198 rss: 43Mb L: 21/140 MS: 4 EraseBytes-ChangeBinInt-InsertByte-ChangeBit-
#60351872	DONE   cov: 441 ft: 928 corp: 248/11918b lim: 4096 exec/s: 498775 rss: 43Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\000" # Uses: 74261
"\377\377\377\377\377\377\377\377" # Uses: 74238
"\015\000\000 " # Uses: 76556
"\012\000\000\000" # Uses: 76963
"\377\377\377\007" # Uses: 75991
"\011\000\000\000" # Uses: 75893
"\002\000\000\000\000\000\000\000" # Uses: 74044
"\000\000\000\000\000\000\000\011" # Uses: 74102
" \000\000\020" # Uses: 76226
"\000\013" # Uses: 76865
"\001\000\000\000\000\000\000\000" # Uses: 74826
"\243\377\377\317" # Uses: 76840
"\003\000\000\000" # Uses: 76589
"\377\377\377\377" # Uses: 76194
"\004\000\000\000\000\000\000\000" # Uses: 74522
"\373*" # Uses: 76907
"\000\002" # Uses: 77328
"^\003" # Uses: 76459
"\015\000\000\000\000\000\000\000" # Uses: 74485
"\002\000\000\200" # Uses: 76143
"*\000\000\000\000\000\000\000" # Uses: 74277
"\200\000\000\035" # Uses: 76480
"\010B" # Uses: 76788
"\012\000\000\000\000\000\000\000" # Uses: 74375
"\000\000\000\000\000\000\001\200" # Uses: 74278
"\002UUUUUUU" # Uses: 74238
"\000\000\000\010" # Uses: 76175
"\377\377\377\377\377\377\377\005" # Uses: 73837
"]\000\000\000\000\000\000\000" # Uses: 74440
"\001\002" # Uses: 76049
"\000\000\000\000" # Uses: 76031
"-\202\000\000" # Uses: 76151
"7\000\000\000\000\000\000\000" # Uses: 73800
"\377\377\377\377\377\377\377\002" # Uses: 74020
"*\003" # Uses: 76439
"\377\377\377\024" # Uses: 75848
"\001\000\000\000\000\000\000\030" # Uses: 74140
"\021\000\000 " # Uses: 76184
"\004&" # Uses: 76668
"*\004" # Uses: 77005
"\032\000\000\200" # Uses: 76257
"\016\000\000\000" # Uses: 76442
"\005\000\000\000" # Uses: 75906
"\341\012\277\213" # Uses: 76147
"\020\000\000 " # Uses: 76041
"\007\000\000\000\000\000\000\000" # Uses: 74338
"\377\377\377\013" # Uses: 76544
"*+" # Uses: 76777
"'\000\000\000\000\000\000\000" # Uses: 74114
"\001\000\000\000\000\000\000(" # Uses: 73538
"\241\003" # Uses: 76398
"*\013" # Uses: 76098
".\003" # Uses: 75992
"\000\000\000\000\000\000\000:" # Uses: 73717
"\001\000\000\000" # Uses: 75614
")\003" # Uses: 75435
"\367\004" # Uses: 74939
"\377\377\377\005" # Uses: 74435
"\376\377\377\377\377\377\377\377" # Uses: 67021
"\000\024" # Uses: 67521
"\016\000\000\300" # Uses: 66655
"0\010" # Uses: 67092
"\034\000\000@" # Uses: 63142
"\006\000" # Uses: 63379
"\006\002\000\024" # Uses: 62346
"\001\000\000\002" # Uses: 61973
"\017\000\000 " # Uses: 61454
"\000\000\000\000\000\000\000\002" # Uses: 53010
":\000\000\000\000\000\000\000" # Uses: 49892
"\006\377/\232" # Uses: 43838
"\001\020" # Uses: 30035
"\200\000\000\001" # Uses: 28964
"?\002" # Uses: 8632
###### End of recommended dictionary. ######
Done 60351872 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.ynJ9ZXKy3t corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.io5ypPhTck corpus/crl -- -max_total_time=120
exit: 0
seconds: 122
```
"\020\000" # Uses: 7498
"\027\000\000\000" # Uses: 7478
"+\006\001" # Uses: 7626
"\003\000\000\000\000\000\000\000" # Uses: 7435
"\007\000\000\000\000\000\000\000" # Uses: 7498
"\376\377\377\377\377\377\377\377" # Uses: 7522
"\020\000\000 " # Uses: 7763
"\000\000\000\000\000\000\002\036" # Uses: 7418
"\374\377\377\377" # Uses: 7521
"1\0350\033\006\003U\004\003\014\024test nitermediate ca" # Uses: 7491
"=\001\000\000\000\000\000\000" # Uses: 7492
"\377\372" # Uses: 7439
"\027\000\000\300" # Uses: 7551
"\377\377\377\377\377\377\377I" # Uses: 7384
"\377\012" # Uses: 7440
"\377\377\377\377\377\377\377\375" # Uses: 7446
"&\000" # Uses: 7292
"\001\000\000\000\000\000\000\005" # Uses: 7616
"c\001\000\000\000\000\000\000" # Uses: 7544
"\023\000" # Uses: 7274
"\377\377\377&" # Uses: 7309
"\000\000\000\000" # Uses: 7279
"\001\000\000\000\000\000\000\222" # Uses: 7165
"\014\000\000\000\000\000\000\000" # Uses: 7266
"\351\377\377_" # Uses: 7348
"U\035\204" # Uses: 7222
"\377\377\377\377\377\377\377\023" # Uses: 7424
"\006\000\000\000\000\000\000\000" # Uses: 7251
"\001\000" # Uses: 7449
"\001\000\000\000\000\000\000\004" # Uses: 7309
"\373\000" # Uses: 7238
"U\032\037" # Uses: 7257
"!\000\000\020" # Uses: 7291
"\377\377\377\177" # Uses: 7184
"\201\000\000\000" # Uses: 7170
"\003\000" # Uses: 7063
"\361\001\000\000\000\000\000\000" # Uses: 7086
"\000\000\000\000\000\000\000 " # Uses: 7100
"\000\000\000\316" # Uses: 7058
"U\035$" # Uses: 7040
"\005\000\000\000\000\000\000\000" # Uses: 7081
"\000\000\000\000\000\000\0002" # Uses: 6965
"\245\000\000\000\000\000\000\000" # Uses: 7057
"\325\377\377\377" # Uses: 6963
"\201\000" # Uses: 6778
"%\000\000\000\000\000\000\000" # Uses: 6795
"\014\000\000\000" # Uses: 6776
"\222\000\000\000\000\000\000\000" # Uses: 6787
"\363\000\000\000\000\000\000\000" # Uses: 6503
"\376\377\377\377\377\377\377\003" # Uses: 6651
"\021\000\000\000\000\000\000\000" # Uses: 6459
"\177\000\000\000" # Uses: 6343
" \000\000\020" # Uses: 6432
"\000\000\000\000\000\000\000\020" # Uses: 6136
"\377\377\377\023" # Uses: 6121
"\214\377\377\377" # Uses: 6152
"\000\377" # Uses: 5935
"\003\000\000\000" # Uses: 5862
"&\006\000\000\000\000\000\000" # Uses: 5884
"U\035w" # Uses: 5670
"\000\000\000\200" # Uses: 5606
"i\000\000\000\000\000\000\000" # Uses: 5399
"3333333\003" # Uses: 5447
"\377\377\377\377\377\377\000\360" # Uses: 5426
"\000\000\000\000\000\000\000p" # Uses: 5387
"\201\000\000\003" # Uses: 5188
"\000\000\000'" # Uses: 5210
"\001\000\000\200" # Uses: 5097
"\000\316" # Uses: 5128
"\375\320" # Uses: 5094
"\006\000\000\200" # Uses: 4399
"\005\000\000\200" # Uses: 4165
"\027\000" # Uses: 3910
"\000\000\000\000\000\000\001\200" # Uses: 3821
"\377\377\377\326" # Uses: 3608
"\376\377\377\326" # Uses: 2930
"?\000\000\010" # Uses: 2552
"\000\000\000\000\000\000\000\004" # Uses: 523
###### End of recommended dictionary. ######
Done 12652284 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.io5ypPhTck corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.4cu5v9yPSY corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 121
```
"\033\000\000\000\000\000\000\000" # Uses: 8794
"\000\000\000\367" # Uses: 8945
"^umPare=ts" # Uses: 8884
"L\000\000\000\000\000\000\000" # Uses: 8876
"Content" # Uses: 8886
"Sequence" # Uses: 8614
"\013\000\000\000" # Uses: 8737
"\000\000\000\371" # Uses: 8829
"ContentTy" # Uses: 8747
"\235\377\377\377" # Uses: 8749
"6\352\226\022\214\211\203\237\266!\370\255\016\036\340\271\302 ob\253{M\242\306vX\223\311\267\316\322" # Uses: 8616
"3\000" # Uses: 8799
"\263\030.(\232\343M\337+\346C\253y\302D0\026\005\372\017\036\252\346\321\017\271)`\012\370M\360" # Uses: 8596
"\365\377\377\377" # Uses: 8616
"z\357\200\2314000e" # Uses: 8484
"NumPase" # Uses: 8471
"\026\000" # Uses: 8230
"\211(\305\223\230\260\361q\300\371o\332\346\253\215\320\364\216\340m\027M\241\014@J\300\001C\307\247I" # Uses: 8097
"\376\377\377\377" # Uses: 8267
")\354Cm\257\372c\322_P,\311\225\"wX\030v\366\211?\353x:\004D\246\365\347:\244\"" # Uses: 8310
"Not.AfterP" # Uses: 7860
"\376\377\377\376" # Uses: 7932
"\000\000\000\000\000\000\000\020" # Uses: 7830
"\000\000\000\011" # Uses: 7567
"\000\000\000\374" # Uses: 7554
"G\000\000\000\000\000\000\000" # Uses: 7587
"\000\000\000\000\000\000\000|" # Uses: 7566
"BlockedSPKI" # Uses: 7353
"NmPuaren" # Uses: 7365
"\377\377\377\361" # Uses: 7141
".\343\214\26333333" # Uses: 6791
"\316\3249\002\253_\265{D#\"\334\016\027*O\265_qx\270\010\371Nx\012o\326\314k\330\030" # Uses: 6531
"\377\377\377\372" # Uses: 6642
"\011\001\000\000\000\000\000\000" # Uses: 6454
"\000\000\000\000\000\000\000\002" # Uses: 6534
"\024\255\030\000\000\000\000\000" # Uses: 6454
"\027\000\000\000" # Uses: 6270
"\377\377\377\007" # Uses: 6224
"6\316u\355\352\200o\011\205\024V\203)NT\333\337\360/\310!\207\014\365\006z0\215\025\004\276:" # Uses: 6092
"ContentTyp*e" # Uses: 6158
"\000\000\000\012" # Uses: 6167
"\001\000\000\000\000\000\000\016" # Uses: 5737
"Q\000\000\000\000\000\000\000" # Uses: 5788
"\022\000" # Uses: 5780
"\017\000" # Uses: 5675
"Num?are=ts" # Uses: 5522
"ContentT" # Uses: 5563
"33\000\000" # Uses: 5541
"1\000\000\000\000\000\000\000" # Uses: 5384
"f\000\000\000\000\000\000\000" # Uses: 5217
"NumPa" # Uses: 5135
"\000\000\000\000\000\000\000?" # Uses: 4963
"\001\000\000\000\000\000\000%" # Uses: 4905
"Js\000\000\000\000\000\000" # Uses: 4957
"\000\031" # Uses: 4918
"\010\000\000\000\000\000\000\000" # Uses: 4832
"\001\000\000\010" # Uses: 4648
"5\000\000\000\000\000\000\000" # Uses: 4373
"\001\000\000\000\000\000\000\035" # Uses: 4241
"\010\000" # Uses: 4472
"NumP" # Uses: 4251
"\000\000\000\000\000\000\000O" # Uses: 4134
"\001\000\000\000\000\000py" # Uses: 3934
"\023dD\020\000\000\000\000" # Uses: 3292
"\357\377\377\377" # Uses: 2840
"\001\000\000\000\000\000\000\010" # Uses: 2267
"\002\251_CC\020\031\351\334\"_\005\364\0313\001\220\336\264\243\361\206\234\252\311\204+@=\313\356w" # Uses: 2258
"NumPare=ts" # Uses: 2041
"M\000\000\000\000\000\000\000" # Uses: 1915
"\310\000\000\000\000\000\000\000" # Uses: 1633
"\377\377\377\377\017B\204\214" # Uses: 1654
"\376\377\377\177\000\000\000\000" # Uses: 1381
"\377\377\377\241" # Uses: 1340
"\001\000\000\000\000\000\000&" # Uses: 1174
"Blocke`" # Uses: 1191
"Delquence" # Uses: 925
"\001\000\000\000\000\000\000\014" # Uses: 654
"{\000\000\000\000\000\000\000" # Uses: 51
###### End of recommended dictionary. ######
Done 18477909 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.4cu5v9yPSY corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.Y5IjVZA11N corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\015\027\000\000" # Uses: 2809
"\000\000\000\000\000\000\000\016" # Uses: 2709
"\377\377\374\320" # Uses: 2857
"\000\000\000\000\000\000\000\014" # Uses: 2635
"\377\377\377\377\377\377\377\002" # Uses: 2585
"\201\000\000\000" # Uses: 2675
"\000\000\000\000\000\000\000\021" # Uses: 2539
"\000\000" # Uses: 2517
"\377\377\223\224" # Uses: 2558
"\001\000\012\002" # Uses: 2476
"\377\377F0" # Uses: 2528
"44" # Uses: 2486
"\037\000\000\000\000\000\000\000" # Uses: 2365
"\0252" # Uses: 2450
"\000\200" # Uses: 2372
"\004\036\000\000" # Uses: 2281
"\377\377\376\376" # Uses: 2211
"\376\377\377\377\377\377\377\177" # Uses: 2271
"\017\000\000\000\000\000\000\000" # Uses: 2199
"\000\011" # Uses: 2210
"\001\0001v" # Uses: 2191
"\001\000\000\000\000\000\000\016" # Uses: 2051
"\024\000\000\000" # Uses: 2060
"\316\377\000\000" # Uses: 2062
"\377\0010\\" # Uses: 2045
"\377\377\004U" # Uses: 2067
"\034\000\000\000\000\000\000\000" # Uses: 1915
"\377\377\377\377\377\377\377\001" # Uses: 1919
"\000\000\377\376" # Uses: 2039
"@8" # Uses: 1926
"\377\377\377\377\377\377\377\017" # Uses: 1819
"\032\000\000\000" # Uses: 1722
"\016\027\000\000" # Uses: 1708
"\201\000" # Uses: 1731
"2\377" # Uses: 1766
"\001\000\000\000\000\000\000\012" # Uses: 1627
"d\000\000\000\000\000\000\000" # Uses: 1593
"\377\377?\010" # Uses: 1710
"\001\000\375\320" # Uses: 1585
"\000\000\000\000\000\000\000\200" # Uses: 1551
"\000\000\002\000" # Uses: 1393
"\000\000\0008" # Uses: 1414
"\377\377\377\377\377\377\377\003" # Uses: 1374
"\000\000\000\000\000\000\000\002" # Uses: 1373
"\015\000\000\000\000\000\000\000" # Uses: 1393
",\000\000\000\000\000\000\000" # Uses: 1265
" \000\000\000\000\000\000\000" # Uses: 1287
"\000\000\000\000\000\000\000\020" # Uses: 1221
"\000\006" # Uses: 1278
"\000\000\000\000\000\000\000\022" # Uses: 1076
"\377\377\377\377\377\377\377W" # Uses: 927
"\377\377\377\377\377\377\377\177" # Uses: 928
"\377\377Y\026" # Uses: 932
"\377\377\377\377\377\377\377\307" # Uses: 902
"\377\377\377\377\336\000\002)" # Uses: 847
"\037\000\000\000" # Uses: 796
"\317\375" # Uses: 739
"1\000\000\000\000\000\000\000" # Uses: 797
"\376\376" # Uses: 763
"\377\377\377\017" # Uses: 683
"\376\320" # Uses: 718
"\376\377\377\377" # Uses: 642
"\031\000\000@" # Uses: 385
"\000\000\000\000\000\000\000\311" # Uses: 397
"\023\000\000\000\000\000\000\000" # Uses: 372
"\377\021" # Uses: 355
"\012\000" # Uses: 293
"\001\00002" # Uses: 279
"\022\000\000\000" # Uses: 299
"1#" # Uses: 218
"\210\203\203\000\000\000\000\000" # Uses: 241
"\024\000\000\000\000\000\000\000" # Uses: 244
"\001\000\000\000\000\000\0007" # Uses: 219
"\001\000\000\000\000\000\000\013" # Uses: 131
"\001\000\000\034" # Uses: 104
"/\000\000\000\000\000\000\000" # Uses: 75
"\001\0000\010" # Uses: 61
"\377\177" # Uses: 50
###### End of recommended dictionary. ######
Done 4915993 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.Y5IjVZA11N corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.DT9dp813NJ corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 114
```
#2227707	REDUCE cov: 2098 ft: 14178 corp: 3452/517Kb lim: 1017 exec/s: 19890 rss: 43Mb L: 8/977 MS: 1 EraseBytes-
#2227848	REDUCE cov: 2098 ft: 14178 corp: 3452/517Kb lim: 1017 exec/s: 19891 rss: 43Mb L: 101/977 MS: 1 EraseBytes-
#2228284	REDUCE cov: 2098 ft: 14178 corp: 3452/517Kb lim: 1017 exec/s: 19895 rss: 43Mb L: 15/977 MS: 1 EraseBytes-
#2228445	REDUCE cov: 2098 ft: 14178 corp: 3452/517Kb lim: 1017 exec/s: 19896 rss: 43Mb L: 86/977 MS: 1 EraseBytes-
#2228602	REDUCE cov: 2098 ft: 14179 corp: 3453/518Kb lim: 1017 exec/s: 19898 rss: 43Mb L: 488/977 MS: 2 CopyPart-CopyPart-
#2228826	REDUCE cov: 2098 ft: 14179 corp: 3453/518Kb lim: 1017 exec/s: 19900 rss: 43Mb L: 27/977 MS: 4 CrossOver-ShuffleBytes-InsertByte-EraseBytes-
#2228932	REDUCE cov: 2098 ft: 14179 corp: 3453/518Kb lim: 1017 exec/s: 19901 rss: 43Mb L: 176/977 MS: 1 EraseBytes-
#2229113	REDUCE cov: 2098 ft: 14179 corp: 3453/518Kb lim: 1017 exec/s: 19902 rss: 43Mb L: 150/977 MS: 1 EraseBytes-
#2229154	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19903 rss: 43Mb L: 255/977 MS: 1 EraseBytes-
#2229312	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19904 rss: 43Mb L: 357/977 MS: 3 ChangeASCIIInt-CMP-EraseBytes- DE: "\001\000\000\000\000\000\000@"-
#2229621	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19907 rss: 43Mb L: 478/977 MS: 4 ShuffleBytes-ShuffleBytes-ChangeASCIIInt-EraseBytes-
#2229854	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19909 rss: 43Mb L: 149/977 MS: 3 ShuffleBytes-ShuffleBytes-EraseBytes-
#2229903	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19909 rss: 43Mb L: 334/977 MS: 4 ChangeASCIIInt-CopyPart-PersAutoDict-EraseBytes- DE: "g\000"-
#2230155	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19912 rss: 43Mb L: 9/977 MS: 2 ChangeByte-EraseBytes-
#2230183	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19912 rss: 43Mb L: 106/977 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#2230366	REDUCE cov: 2098 ft: 14179 corp: 3453/517Kb lim: 1017 exec/s: 19913 rss: 43Mb L: 8/977 MS: 3 CMP-ShuffleBytes-EraseBytes- DE: "\377\377"-
#2230545	REDUCE cov: 2098 ft: 14180 corp: 3454/518Kb lim: 1017 exec/s: 19915 rss: 43Mb L: 311/977 MS: 4 InsertByte-CopyPart-InsertRepeatedBytes-CopyPart-
#2230702	REDUCE cov: 2098 ft: 14180 corp: 3454/518Kb lim: 1017 exec/s: 19916 rss: 43Mb L: 38/977 MS: 2 ChangeBinInt-EraseBytes-
#2230724	REDUCE cov: 2098 ft: 14180 corp: 3454/518Kb lim: 1017 exec/s: 19917 rss: 43Mb L: 24/977 MS: 2 ChangeBit-EraseBytes-
#2231100	REDUCE cov: 2098 ft: 14180 corp: 3454/518Kb lim: 1017 exec/s: 19920 rss: 43Mb L: 166/977 MS: 1 EraseBytes-
#2231546	REDUCE cov: 2098 ft: 14180 corp: 3454/518Kb lim: 1017 exec/s: 19924 rss: 43Mb L: 9/977 MS: 1 EraseBytes-
#2231871	NEW    cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1017 exec/s: 19927 rss: 43Mb L: 747/977 MS: 5 CrossOver-CrossOver-ChangeByte-PersAutoDict-CopyPart- DE: "$\000\000\000"-
#2232042	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1017 exec/s: 19928 rss: 43Mb L: 566/977 MS: 1 EraseBytes-
#2232348	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1017 exec/s: 19931 rss: 43Mb L: 61/977 MS: 1 EraseBytes-
#2233297	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1026 exec/s: 19940 rss: 43Mb L: 503/977 MS: 4 ChangeByte-ChangeASCIIInt-PersAutoDict-EraseBytes- DE: "07"-
#2233668	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1026 exec/s: 19943 rss: 43Mb L: 9/977 MS: 1 EraseBytes-
#2233819	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1026 exec/s: 19944 rss: 43Mb L: 497/977 MS: 1 EraseBytes-
#2234110	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1026 exec/s: 19947 rss: 43Mb L: 18/977 MS: 1 EraseBytes-
#2234226	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1026 exec/s: 19948 rss: 43Mb L: 81/977 MS: 1 EraseBytes-
#2234792	REDUCE cov: 2098 ft: 14181 corp: 3455/518Kb lim: 1026 exec/s: 19953 rss: 43Mb L: 670/977 MS: 1 EraseBytes-
#2234976	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1026 exec/s: 19955 rss: 43Mb L: 925/977 MS: 4 InsertRepeatedBytes-ChangeBit-CrossOver-CopyPart-
#2235292	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1026 exec/s: 19957 rss: 43Mb L: 65/977 MS: 1 EraseBytes-
#2236363	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1036 exec/s: 19967 rss: 43Mb L: 6/977 MS: 1 EraseBytes-
#2236414	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1036 exec/s: 19967 rss: 43Mb L: 65/977 MS: 1 EraseBytes-
#2236822	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1036 exec/s: 19794 rss: 43Mb L: 72/977 MS: 3 ChangeBinInt-ShuffleBytes-EraseBytes-
#2237184	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1036 exec/s: 19798 rss: 43Mb L: 521/977 MS: 2 CopyPart-EraseBytes-
#2237425	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1036 exec/s: 19800 rss: 43Mb L: 34/977 MS: 1 EraseBytes-
#2238541	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1046 exec/s: 19810 rss: 43Mb L: 43/977 MS: 1 EraseBytes-
#2238542	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1046 exec/s: 19810 rss: 43Mb L: 166/977 MS: 1 EraseBytes-
#2238578	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1046 exec/s: 19810 rss: 43Mb L: 86/977 MS: 1 EraseBytes-
#2238855	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1046 exec/s: 19812 rss: 43Mb L: 39/977 MS: 2 InsertByte-EraseBytes-
#2239156	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1046 exec/s: 19815 rss: 43Mb L: 29/977 MS: 1 EraseBytes-
#2239413	REDUCE cov: 2098 ft: 14183 corp: 3456/519Kb lim: 1046 exec/s: 19817 rss: 43Mb L: 342/977 MS: 2 ShuffleBytes-EraseBytes-
#2239562	REDUCE cov: 2098 ft: 14184 corp: 3457/519Kb lim: 1046 exec/s: 19819 rss: 43Mb L: 405/977 MS: 4 ShuffleBytes-InsertByte-PersAutoDict-CrossOver- DE: "\377\377 7"-
#2239574	REDUCE cov: 2098 ft: 14184 corp: 3457/519Kb lim: 1046 exec/s: 19819 rss: 43Mb L: 239/977 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\377\035\377\253\274"-
#2239590	REDUCE cov: 2098 ft: 14184 corp: 3457/519Kb lim: 1046 exec/s: 19819 rss: 43Mb L: 70/977 MS: 1 EraseBytes-
#2239886	REDUCE cov: 2098 ft: 14184 corp: 3457/519Kb lim: 1046 exec/s: 19822 rss: 43Mb L: 110/977 MS: 1 EraseBytes-
#2239927	REDUCE cov: 2098 ft: 14184 corp: 3457/519Kb lim: 1046 exec/s: 19822 rss: 43Mb L: 30/977 MS: 1 EraseBytes-

thread '<unnamed>' (5126) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5126== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 1 CopyPart-; base unit: eb2d02312a01de020e57ad4918dbf8188ea4a6e9
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-f6c87f25002913435e68e24d04d1dbc157126f0d

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-f6c87f25002913435e68e24d04d1dbc157126f0d

Output of `std::fmt::Debug`:

	[49, 50, 55, 48, 48, 48, 32, 120, 110, 45, 45, 64, 0, 0, 1, 0, 0, 0, 0, 0, 0, 17, 45, 64, 51, 45, 98, 106, 52, 97, 54, 98, 68, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 116, 97, 122, 122, 109, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 70, 52, 98, 54, 119, 97, 70, 70, 70, 70, 70, 70, 70, 102, 70, 199, 179, 122, 122, 122, 122, 83, 83, 83, 83, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 81, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 98, 106, 52, 97, 54, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 113, 122, 122, 122, 122, 54, 98, 70, 70, 70, 70, 70, 122, 119, 119, 119, 122, 119, 122, 119, 64, 0, 0, 1, 0, 0, 0, 0, 0, 0, 17, 45, 64, 51, 45, 98, 106, 52, 97, 54, 98, 68, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 116, 97, 122, 122, 109, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 70, 52, 98, 54, 119, 97, 70, 70, 70, 70, 70, 70, 70, 102, 70, 199, 179, 122, 122, 122, 122, 83, 83, 83, 83, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 81, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 98, 106, 52, 97, 54, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 54, 97, 70, 52, 98, 54, 119, 97, 70, 70, 70, 70, 70, 70, 70, 102, 70, 199, 179, 54, 98, 70, 70, 70, 70, 70, 70, 70, 70, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 116, 10]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-f6c87f25002913435e68e24d04d1dbc157126f0d

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-f6c87f25002913435e68e24d04d1dbc157126f0d

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.DT9dp813NJ corpus/dns_hosts_parse`
```
reasons:
```
17469-#2239886	REDUCE cov: 2098 ft: 14184 corp: 3457/519Kb lim: 1046 exec/s: 19822 rss: 43Mb L: 110/977 MS: 1 EraseBytes-
17470-#2239927	REDUCE cov: 2098 ft: 14184 corp: 3457/519Kb lim: 1046 exec/s: 19822 rss: 43Mb L: 30/977 MS: 1 EraseBytes-
17471-
17472:thread '<unnamed>' (5126) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
17473-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
17474-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
17475-==5126== ERROR: libFuzzer: deadly signal
17476-NOTE: libFuzzer has rudimentary signal handlers.
17477-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
17478-SUMMARY: libFuzzer: deadly signal
17479-MS: 1 CopyPart-; base unit: eb2d02312a01de020e57ad4918dbf8188ea4a6e9
17480-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-f6c87f25002913435e68e24d04d1dbc157126f0d
17481-
17482-────────────────────────────────────────────────────────────────────────────────
17483-
17484-Failing input:
17485-
17486-	artifacts/dns_hosts_parse/crash-f6c87f25002913435e68e24d04d1dbc157126f0d
17487-
17488-Output of `std::fmt::Debug`:
17489-
17490-	[49, 50, 55, 48, 48, 48, 32, 120, 110, 45, 45, 64, 0, 0, 1, 0, 0, 0, 0, 0, 0, 17, 45, 64, 51, 45, 98, 106, 52, 97, 54, 98, 68, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 116, 97, 122, 122, 109, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 70, 52, 98, 54, 119, 97, 70, 70, 70, 70, 70, 70, 70, 102, 70, 199, 179, 122, 122, 122, 122, 83, 83, 83, 83, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 81, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 98, 106, 52, 97, 54, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 113, 122, 122, 122, 122, 54, 98, 70, 70, 70, 70, 70, 122, 119, 119, 119, 122, 119, 122, 119, 64, 0, 0, 1, 0, 0, 0, 0, 0, 0, 17, 45, 64, 51, 45, 98, 106, 52, 97, 54, 98, 68, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 116, 97, 122, 122, 109, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 122, 122, 122, 122, 106, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 100, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 119, 55, 97, 70, 52, 98, 54, 119, 97, 70, 70, 70, 70, 70, 70, 70, 102, 70, 199, 179, 122, 122, 122, 122, 83, 83, 83, 83, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 81, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 114, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 98, 106, 52, 97, 54, 65, 65, 122, 122, 122, 122, 122, 122, 122, 122, 122, 119, 119, 119, 119, 119, 119, 119, 54, 97, 70, 52, 98, 54, 119, 97, 70, 70, 70, 70, 70, 70, 70, 102, 70, 199, 179, 54, 98, 70, 70, 70, 70, 70, 70, 70, 70, 122, 122, 122, 122, 122, 122, 122, 122, 115, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 122, 116, 10]
17491-
17492-Reproduce with:
17493-
17494-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-f6c87f25002913435e68e24d04d1dbc157126f0d
17495-
17496-Minimize test case with:
17497-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.oe27E1emN3 corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#247833	REDUCE cov: 44 ft: 64 corp: 24/531b lim: 2375 exec/s: 0 rss: 43Mb L: 25/107 MS: 3 CopyPart-ChangeBit-EraseBytes-
#374393	REDUCE cov: 44 ft: 64 corp: 24/525b lim: 3629 exec/s: 0 rss: 43Mb L: 23/107 MS: 5 InsertByte-ChangeBit-ChangeByte-ChangeBinInt-EraseBytes-
#391016	REDUCE cov: 44 ft: 64 corp: 24/524b lim: 3794 exec/s: 0 rss: 43Mb L: 18/107 MS: 3 EraseBytes-ChangeByte-CMP- DE: "\001\000"-
#427952	REDUCE cov: 44 ft: 64 corp: 24/523b lim: 4096 exec/s: 0 rss: 43Mb L: 17/107 MS: 1 EraseBytes-
#472774	REDUCE cov: 44 ft: 64 corp: 24/522b lim: 4096 exec/s: 0 rss: 43Mb L: 22/107 MS: 2 ChangeBinInt-EraseBytes-
#834563	REDUCE cov: 44 ft: 64 corp: 24/516b lim: 4096 exec/s: 0 rss: 43Mb L: 19/107 MS: 4 ChangeBinInt-EraseBytes-ChangeBit-CrossOver-
#909498	REDUCE cov: 44 ft: 64 corp: 24/514b lim: 4096 exec/s: 0 rss: 43Mb L: 29/107 MS: 5 InsertByte-ShuffleBytes-CrossOver-EraseBytes-ChangeBit-
#932425	REDUCE cov: 44 ft: 64 corp: 24/513b lim: 4096 exec/s: 0 rss: 43Mb L: 27/107 MS: 2 EraseBytes-ChangeBit-
#962173	REDUCE cov: 44 ft: 64 corp: 24/507b lim: 4096 exec/s: 0 rss: 43Mb L: 21/107 MS: 3 ChangeByte-EraseBytes-CrossOver-
#974725	REDUCE cov: 44 ft: 64 corp: 24/506b lim: 4096 exec/s: 0 rss: 43Mb L: 20/107 MS: 2 EraseBytes-InsertByte-
#983901	REDUCE cov: 44 ft: 64 corp: 24/505b lim: 4096 exec/s: 0 rss: 43Mb L: 60/107 MS: 1 EraseBytes-
#1138333	REDUCE cov: 44 ft: 64 corp: 24/504b lim: 4096 exec/s: 0 rss: 43Mb L: 106/106 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#1328476	REDUCE cov: 44 ft: 64 corp: 24/497b lim: 4096 exec/s: 0 rss: 43Mb L: 26/106 MS: 3 CrossOver-ChangeASCIIInt-EraseBytes-
#1450545	REDUCE cov: 44 ft: 64 corp: 24/496b lim: 4096 exec/s: 0 rss: 43Mb L: 44/106 MS: 4 CopyPart-CrossOver-ChangeASCIIInt-EraseBytes-
#1789210	REDUCE cov: 44 ft: 64 corp: 24/494b lim: 4096 exec/s: 1789210 rss: 43Mb L: 24/106 MS: 2 EraseBytes-CrossOver-
#2322948	REDUCE cov: 44 ft: 64 corp: 24/493b lim: 4096 exec/s: 2322948 rss: 43Mb L: 59/106 MS: 3 PersAutoDict-PersAutoDict-EraseBytes- DE: "\000\000"-"\001\000"-
#2423743	REDUCE cov: 44 ft: 64 corp: 24/478b lim: 4096 exec/s: 2423743 rss: 43Mb L: 14/106 MS: 5 CopyPart-EraseBytes-CrossOver-ChangeBinInt-EraseBytes-
#2569565	REDUCE cov: 44 ft: 64 corp: 24/477b lim: 4096 exec/s: 2569565 rss: 43Mb L: 58/106 MS: 2 EraseBytes-CMP- DE: "\001\000"-
#2987589	REDUCE cov: 44 ft: 64 corp: 24/476b lim: 4096 exec/s: 2987589 rss: 43Mb L: 43/106 MS: 4 ChangeByte-EraseBytes-PersAutoDict-ShuffleBytes- DE: "\001\000"-
#3120904	REDUCE cov: 44 ft: 64 corp: 24/475b lim: 4096 exec/s: 3120904 rss: 43Mb L: 21/106 MS: 5 ShuffleBytes-EraseBytes-CopyPart-ChangeBinInt-CMP- DE: "\001\000"-
#3150902	REDUCE cov: 44 ft: 64 corp: 24/474b lim: 4096 exec/s: 3150902 rss: 43Mb L: 57/106 MS: 3 CopyPart-ChangeASCIIInt-EraseBytes-
#3313554	REDUCE cov: 44 ft: 64 corp: 24/473b lim: 4096 exec/s: 3313554 rss: 43Mb L: 105/105 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#3450187	REDUCE cov: 44 ft: 64 corp: 24/472b lim: 4096 exec/s: 3450187 rss: 43Mb L: 104/104 MS: 3 CopyPart-InsertByte-EraseBytes-
#3482944	REDUCE cov: 44 ft: 64 corp: 24/471b lim: 4096 exec/s: 1741472 rss: 43Mb L: 42/104 MS: 3 PersAutoDict-ChangeByte-EraseBytes- DE: "\001\000"-
#3617513	REDUCE cov: 44 ft: 64 corp: 24/470b lim: 4096 exec/s: 1808756 rss: 43Mb L: 103/103 MS: 4 PersAutoDict-ChangeBit-EraseBytes-PersAutoDict- DE: "\001\000"-"\001\000"-
#4029853	REDUCE cov: 44 ft: 64 corp: 24/467b lim: 4096 exec/s: 2014926 rss: 43Mb L: 39/103 MS: 5 ChangeBit-CrossOver-PersAutoDict-PersAutoDict-EraseBytes- DE: "\377\377"-"\377\377"-
#4053563	REDUCE cov: 44 ft: 64 corp: 24/466b lim: 4096 exec/s: 2026781 rss: 43Mb L: 56/103 MS: 5 ChangeBit-PersAutoDict-CMP-CopyPart-EraseBytes- DE: "\000\000"-"\377\377"-
#4067910	REDUCE cov: 44 ft: 64 corp: 24/465b lim: 4096 exec/s: 2033955 rss: 43Mb L: 55/103 MS: 2 CrossOver-EraseBytes-
#4194304	pulse  cov: 44 ft: 64 corp: 24/465b lim: 4096 exec/s: 2097152 rss: 43Mb
#4196627	REDUCE cov: 44 ft: 64 corp: 24/464b lim: 4096 exec/s: 2098313 rss: 43Mb L: 38/103 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#4210141	REDUCE cov: 44 ft: 64 corp: 24/459b lim: 4096 exec/s: 2105070 rss: 43Mb L: 33/103 MS: 4 CMP-EraseBytes-ChangeBit-CopyPart- DE: "\000\000\000\000"-
#4625041	REDUCE cov: 44 ft: 64 corp: 24/458b lim: 4096 exec/s: 2312520 rss: 43Mb L: 102/102 MS: 5 ChangeASCIIInt-ChangeBit-CMP-CopyPart-EraseBytes- DE: "\003\000\000\000\000\000\000\000"-
#4662112	REDUCE cov: 44 ft: 64 corp: 24/457b lim: 4096 exec/s: 2331056 rss: 43Mb L: 32/102 MS: 1 EraseBytes-
#4784561	REDUCE cov: 44 ft: 64 corp: 24/456b lim: 4096 exec/s: 2392280 rss: 43Mb L: 101/101 MS: 4 CopyPart-ChangeBinInt-ChangeBinInt-EraseBytes-
#5148729	REDUCE cov: 44 ft: 64 corp: 24/455b lim: 4096 exec/s: 2574364 rss: 43Mb L: 100/100 MS: 3 PersAutoDict-ChangeByte-EraseBytes- DE: "\377\377"-
#5293058	REDUCE cov: 44 ft: 64 corp: 24/453b lim: 4096 exec/s: 1764352 rss: 43Mb L: 53/100 MS: 4 CrossOver-ShuffleBytes-ChangeASCIIInt-EraseBytes-
#5765464	REDUCE cov: 44 ft: 64 corp: 24/452b lim: 4096 exec/s: 1921821 rss: 43Mb L: 52/100 MS: 1 EraseBytes-
#6309096	REDUCE cov: 44 ft: 64 corp: 24/451b lim: 4096 exec/s: 2103032 rss: 43Mb L: 99/99 MS: 2 EraseBytes-CrossOver-
#6362314	REDUCE cov: 44 ft: 64 corp: 24/450b lim: 4096 exec/s: 2120771 rss: 43Mb L: 51/99 MS: 3 EraseBytes-CrossOver-CopyPart-
#6459824	REDUCE cov: 44 ft: 64 corp: 24/448b lim: 4096 exec/s: 2153274 rss: 43Mb L: 30/99 MS: 5 CopyPart-ChangeBit-ChangeByte-EraseBytes-InsertByte-
#6477190	REDUCE cov: 44 ft: 64 corp: 24/447b lim: 4096 exec/s: 2159063 rss: 43Mb L: 50/99 MS: 1 EraseBytes-
#6517468	REDUCE cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 2172489 rss: 43Mb L: 49/99 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#6564245	REDUCE cov: 44 ft: 64 corp: 24/445b lim: 4096 exec/s: 2188081 rss: 43Mb L: 29/99 MS: 2 CrossOver-EraseBytes-
#6632523	REDUCE cov: 44 ft: 64 corp: 24/444b lim: 4096 exec/s: 2210841 rss: 43Mb L: 98/98 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#6989660	REDUCE cov: 44 ft: 64 corp: 24/443b lim: 4096 exec/s: 2329886 rss: 43Mb L: 97/97 MS: 2 CopyPart-EraseBytes-
#7491848	REDUCE cov: 44 ft: 64 corp: 24/442b lim: 4096 exec/s: 1872962 rss: 43Mb L: 23/97 MS: 3 CMP-EraseBytes-CMP- DE: "\000\000\000\000"-"\001\000"-
#7656250	REDUCE cov: 44 ft: 64 corp: 24/440b lim: 4096 exec/s: 1914062 rss: 43Mb L: 95/95 MS: 2 ChangeBit-EraseBytes-
#7719004	REDUCE cov: 44 ft: 64 corp: 24/439b lim: 4096 exec/s: 1929751 rss: 43Mb L: 94/94 MS: 4 ChangeBinInt-CopyPart-ShuffleBytes-EraseBytes-
#7725262	REDUCE cov: 44 ft: 64 corp: 24/436b lim: 4096 exec/s: 1931315 rss: 43Mb L: 91/91 MS: 3 EraseBytes-ChangeBit-CopyPart-
#7832860	REDUCE cov: 44 ft: 64 corp: 24/435b lim: 4096 exec/s: 1958215 rss: 43Mb L: 48/91 MS: 3 CopyPart-CMP-EraseBytes- DE: "\376\377\377\377\377\377\377\376"-
#7846171	REDUCE cov: 44 ft: 64 corp: 24/434b lim: 4096 exec/s: 1961542 rss: 43Mb L: 90/90 MS: 1 EraseBytes-
#7987552	REDUCE cov: 44 ft: 64 corp: 24/433b lim: 4096 exec/s: 1996888 rss: 43Mb L: 89/89 MS: 1 EraseBytes-
#8285505	REDUCE cov: 44 ft: 64 corp: 24/432b lim: 4096 exec/s: 2071376 rss: 43Mb L: 47/89 MS: 3 CopyPart-CrossOver-EraseBytes-
#8383408	REDUCE cov: 44 ft: 64 corp: 24/431b lim: 4096 exec/s: 2095852 rss: 43Mb L: 46/89 MS: 3 PersAutoDict-ChangeBinInt-EraseBytes- DE: "\001\000"-
#8388608	pulse  cov: 44 ft: 64 corp: 24/431b lim: 4096 exec/s: 2097152 rss: 43Mb
#9639684	REDUCE cov: 44 ft: 64 corp: 24/430b lim: 4096 exec/s: 1927936 rss: 43Mb L: 88/88 MS: 1 EraseBytes-
#9911698	REDUCE cov: 44 ft: 64 corp: 24/427b lim: 4096 exec/s: 1982339 rss: 43Mb L: 85/85 MS: 4 EraseBytes-InsertByte-EraseBytes-CopyPart-
#9955646	REDUCE cov: 44 ft: 64 corp: 24/426b lim: 4096 exec/s: 1991129 rss: 43Mb L: 45/85 MS: 3 CopyPart-PersAutoDict-EraseBytes- DE: "\377\377"-
#10312157	REDUCE cov: 44 ft: 64 corp: 24/425b lim: 4096 exec/s: 2062431 rss: 43Mb L: 84/84 MS: 1 EraseBytes-
#10730509	REDUCE cov: 44 ft: 64 corp: 24/424b lim: 4096 exec/s: 1788418 rss: 43Mb L: 83/83 MS: 2 EraseBytes-PersAutoDict- DE: "\001\000"-
#15448892	REDUCE cov: 44 ft: 64 corp: 24/423b lim: 4096 exec/s: 1931111 rss: 43Mb L: 82/82 MS: 3 CrossOver-ChangeBinInt-EraseBytes-
#16235137	REDUCE cov: 44 ft: 64 corp: 24/422b lim: 4096 exec/s: 1803904 rss: 43Mb L: 81/81 MS: 5 CopyPart-EraseBytes-CopyPart-ChangeByte-EraseBytes-
#16521640	REDUCE cov: 44 ft: 64 corp: 24/421b lim: 4096 exec/s: 1835737 rss: 43Mb L: 80/80 MS: 3 ChangeByte-ChangeByte-EraseBytes-
#16777216	pulse  cov: 44 ft: 64 corp: 24/421b lim: 4096 exec/s: 1864135 rss: 43Mb
#17400552	REDUCE cov: 44 ft: 64 corp: 24/420b lim: 4096 exec/s: 1933394 rss: 43Mb L: 79/79 MS: 2 EraseBytes-CopyPart-
#17401249	REDUCE cov: 44 ft: 64 corp: 24/419b lim: 4096 exec/s: 1933472 rss: 43Mb L: 78/78 MS: 2 ShuffleBytes-EraseBytes-
#17416422	REDUCE cov: 44 ft: 64 corp: 24/418b lim: 4096 exec/s: 1935158 rss: 43Mb L: 77/77 MS: 3 ChangeBinInt-EraseBytes-CrossOver-
#33554432	pulse  cov: 44 ft: 64 corp: 24/418b lim: 4096 exec/s: 1766022 rss: 43Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/418b lim: 4096 exec/s: 1766022 rss: 43Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/418b lim: 4096 exec/s: 1766022 rss: 43Mb
#212205002	DONE   cov: 44 ft: 64 corp: 24/418b lim: 4096 exec/s: 1753760 rss: 43Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 3366401
"\000\000" # Uses: 3364662
"\001\000" # Uses: 3346058
"\000\000\000\000" # Uses: 3181805
"\003\000\000\000\000\000\000\000" # Uses: 3087512
"\376\377\377\377\377\377\377\376" # Uses: 3033213
###### End of recommended dictionary. ######
Done 212205002 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.oe27E1emN3 corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.WpHyNGpyAQ corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#32476939	REDUCE cov: 247 ft: 684 corp: 131/16225b lim: 4096 exec/s: 279973 rss: 43Mb L: 697/2227 MS: 4 InsertByte-ShuffleBytes-CrossOver-EraseBytes-
#32481285	REDUCE cov: 247 ft: 684 corp: 131/16218b lim: 4096 exec/s: 280011 rss: 43Mb L: 235/2227 MS: 1 EraseBytes-
#32498723	REDUCE cov: 247 ft: 684 corp: 131/16213b lim: 4096 exec/s: 280161 rss: 43Mb L: 230/2227 MS: 3 InsertByte-ChangeBit-EraseBytes-
#32502729	REDUCE cov: 247 ft: 684 corp: 131/16211b lim: 4096 exec/s: 280195 rss: 43Mb L: 135/2227 MS: 1 EraseBytes-
#32564358	REDUCE cov: 247 ft: 684 corp: 131/16209b lim: 4096 exec/s: 278327 rss: 43Mb L: 228/2227 MS: 4 ChangeByte-ChangeBinInt-EraseBytes-CrossOver-
#32607744	REDUCE cov: 247 ft: 684 corp: 131/16207b lim: 4096 exec/s: 278698 rss: 43Mb L: 226/2227 MS: 1 EraseBytes-
#32624521	REDUCE cov: 247 ft: 684 corp: 131/16175b lim: 4096 exec/s: 278842 rss: 43Mb L: 724/2227 MS: 2 ShuffleBytes-EraseBytes-
#32631742	REDUCE cov: 247 ft: 684 corp: 131/16151b lim: 4096 exec/s: 278903 rss: 43Mb L: 1034/2227 MS: 1 EraseBytes-
#32693269	REDUCE cov: 247 ft: 684 corp: 131/16137b lim: 4096 exec/s: 279429 rss: 43Mb L: 1020/2227 MS: 2 ChangeBinInt-EraseBytes-
#33064655	REDUCE cov: 247 ft: 684 corp: 131/16133b lim: 4096 exec/s: 277854 rss: 43Mb L: 1399/2227 MS: 1 EraseBytes-
#33256721	REDUCE cov: 247 ft: 684 corp: 131/16128b lim: 4096 exec/s: 277139 rss: 43Mb L: 692/2227 MS: 1 EraseBytes-
#33323042	REDUCE cov: 247 ft: 684 corp: 131/16112b lim: 4096 exec/s: 277692 rss: 43Mb L: 1383/2227 MS: 1 EraseBytes-
#33369828	REDUCE cov: 247 ft: 684 corp: 131/16111b lim: 4096 exec/s: 278081 rss: 43Mb L: 723/2227 MS: 1 EraseBytes-
#33448794	REDUCE cov: 247 ft: 684 corp: 131/16110b lim: 4096 exec/s: 278739 rss: 43Mb L: 1382/2227 MS: 1 EraseBytes-
#33484289	DONE   cov: 247 ft: 684 corp: 131/16110b lim: 4096 exec/s: 276729 rss: 43Mb
###### Recommended dictionary. ######
"\012\000\000\000\000\000\000\000" # Uses: 62612
"UUUUUUU\005" # Uses: 63166
"\377\377\377\377\377\377\377-" # Uses: 62013
"\001\000\000\003" # Uses: 62484
"\377\377" # Uses: 62436
"-\000\000\000\000\000\000\000" # Uses: 62828
"\001\373" # Uses: 63148
"\377\377\377\377\377\377\377\377" # Uses: 62494
"\377," # Uses: 62554
"\014\000\000\000\000\000\000\000" # Uses: 62334
"\003\000\000\000\000\000\000\000" # Uses: 62505
"\377\377\377\377\377\377\377\027" # Uses: 62110
"\003www\006\347oog,e\003com\000\000\001\000\001" # Uses: 61736
"\000\000\000\000\000\000\000\010" # Uses: 62165
"\003wwg\006google\003com\000\000\001\000\001" # Uses: 61906
"\211\377\377\377" # Uses: 62917
"\003www\006google\003com\000\000\001\000\001" # Uses: 61849
"\001\000ame" # Uses: 62668
"!\000\000\000\000\000\000\000" # Uses: 62352
"\251\252\252\252\252\252\252\012" # Uses: 61810
"\377\377\377\375" # Uses: 62483
"\000\000\000\210" # Uses: 62015
"\001\000\000\000\000\000\000T" # Uses: 62286
"%\000\000\000\000\000\000\000" # Uses: 61648
"\003www\006goo\265le\003com\000\000\001\000\001" # Uses: 61645
"\003www\006google\003cog\000\000\001\000\001" # Uses: 61034
"\225\377\377\377" # Uses: 62028
"\003www\006google\001\000\001\300\014\000\005\000\001" # Uses: 60918
"\007\000\000\000\000\000\000\000" # Uses: 61561
"\000\000\000\000\000\000\000\000" # Uses: 61598
"\020\000\000\000\000\000\000\000" # Uses: 61462
"\001]" # Uses: 61963
"\377\377\377\224" # Uses: 62045
"v\210\201w\006google\003com\000\000\001\000\001" # Uses: 61034
"\001\000\000\000\000\0002\\" # Uses: 61591
"b\000\000\000\000\000\000\000" # Uses: 61714
"\003www\006googSe\003com\000\000\001\000\001" # Uses: 61169
"\010\000\000\000\000\000\000\000" # Uses: 61919
"\377\000\000\000\000\000\000\000" # Uses: 61377
"\000\000\034\000\001" # Uses: 60800
"\377\377\377\374" # Uses: 60741
"e\000" # Uses: 58466
"\000\000\000\266" # Uses: 57193
"\377\377\377\377\377\377\377$" # Uses: 55154
"\001\000\000\000\000\000\000\000" # Uses: 44902
"\001\000\000\000\000\000\000\017" # Uses: 45195
"\003www\006go\003www\006\347oog,e\003com\000\000\001\000\001" # Uses: 44181
"\376\377\377\377" # Uses: 43425
"\377\377\377\377\377\377\377\001" # Uses: 42036
",\000\000\000" # Uses: 40980
"\377\377\377\377\377\377\377\000" # Uses: 30293
"\004\000\000\000" # Uses: 24075
"\001g" # Uses: 21128
"\000\000\000\000\000\000\001\255" # Uses: 10726
"\013\000\000\000\000\000\000\000" # Uses: 6813
"I$\000\000\000\000\000\000" # Uses: 4185
"\001\000\000\000\000\000\000$" # Uses: 3923
"\000\000\000\222" # Uses: 3171
"\022\000" # Uses: 2898
"\001\000\000\000\000\000\000\030" # Uses: 2134
"\000\000\000\376" # Uses: 1861
"\000\000\000\000\000\000\001\250" # Uses: 1531
###### End of recommended dictionary. ######
Done 33484289 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.WpHyNGpyAQ corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.C2tnCKJbRf corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#18567370	REDUCE cov: 101 ft: 291 corp: 63/1870b lim: 4096 exec/s: 1092198 rss: 42Mb L: 121/132 MS: 2 ShuffleBytes-EraseBytes-
#18575243	REDUCE cov: 101 ft: 291 corp: 63/1864b lim: 4096 exec/s: 1092661 rss: 42Mb L: 115/132 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#18604034	REDUCE cov: 101 ft: 291 corp: 63/1857b lim: 4096 exec/s: 1094354 rss: 42Mb L: 108/132 MS: 1 EraseBytes-
#18725200	REDUCE cov: 101 ft: 291 corp: 63/1854b lim: 4096 exec/s: 1040288 rss: 42Mb L: 105/132 MS: 1 EraseBytes-
#20575996	REDUCE cov: 101 ft: 293 corp: 64/1959b lim: 4096 exec/s: 1082947 rss: 42Mb L: 105/132 MS: 1 ChangeByte-
#20757364	REDUCE cov: 101 ft: 293 corp: 64/1949b lim: 4096 exec/s: 1037868 rss: 42Mb L: 84/132 MS: 3 InsertByte-ChangeBit-EraseBytes-
#20775075	REDUCE cov: 101 ft: 293 corp: 64/1946b lim: 4096 exec/s: 1038753 rss: 42Mb L: 81/132 MS: 1 EraseBytes-
#20775172	REDUCE cov: 101 ft: 293 corp: 64/1944b lim: 4096 exec/s: 1038758 rss: 42Mb L: 79/132 MS: 2 ChangeByte-EraseBytes-
#20843404	REDUCE cov: 101 ft: 293 corp: 64/1943b lim: 4096 exec/s: 1042170 rss: 42Mb L: 78/132 MS: 2 ShuffleBytes-EraseBytes-
#21236217	REDUCE cov: 101 ft: 293 corp: 64/1941b lim: 4096 exec/s: 1061810 rss: 42Mb L: 9/132 MS: 3 EraseBytes-ChangeBit-ChangeBinInt-
#21940796	REDUCE cov: 101 ft: 293 corp: 64/1940b lim: 4096 exec/s: 1044799 rss: 42Mb L: 10/132 MS: 4 PersAutoDict-ChangeByte-EraseBytes-ChangeBit- DE: "\024\000\000\000\000\000\000\000"-
#23568380	REDUCE cov: 101 ft: 293 corp: 64/1932b lim: 4096 exec/s: 1071290 rss: 42Mb L: 7/132 MS: 4 PersAutoDict-ChangeBit-EraseBytes-EraseBytes- DE: "\024\000"-
#24019208	REDUCE cov: 101 ft: 293 corp: 64/1929b lim: 4096 exec/s: 1044313 rss: 42Mb L: 4/132 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#24708703	REDUCE cov: 101 ft: 293 corp: 64/1928b lim: 4096 exec/s: 1074291 rss: 42Mb L: 20/132 MS: 5 ChangeBit-ChangeBit-EraseBytes-ChangeBit-ChangeBit-
#24942110	REDUCE cov: 101 ft: 293 corp: 64/1901b lim: 4096 exec/s: 1039254 rss: 42Mb L: 67/132 MS: 2 ChangeByte-EraseBytes-
#27909464	REDUCE cov: 101 ft: 293 corp: 64/1898b lim: 4096 exec/s: 1073440 rss: 42Mb L: 42/132 MS: 4 ChangeBit-CrossOver-EraseBytes-ChangeBit-
#27912535	REDUCE cov: 101 ft: 293 corp: 64/1895b lim: 4096 exec/s: 1073559 rss: 42Mb L: 39/132 MS: 1 EraseBytes-
#27937931	REDUCE cov: 101 ft: 293 corp: 64/1894b lim: 4096 exec/s: 1034738 rss: 42Mb L: 38/132 MS: 1 EraseBytes-
#28039283	REDUCE cov: 101 ft: 293 corp: 64/1893b lim: 4096 exec/s: 1038491 rss: 42Mb L: 37/132 MS: 2 ChangeByte-EraseBytes-
#29937459	REDUCE cov: 101 ft: 293 corp: 64/1892b lim: 4096 exec/s: 1069194 rss: 42Mb L: 104/132 MS: 1 EraseBytes-
#33554432	pulse  cov: 101 ft: 293 corp: 64/1892b lim: 4096 exec/s: 1048576 rss: 42Mb
#36107340	REDUCE cov: 101 ft: 293 corp: 64/1891b lim: 4096 exec/s: 1061980 rss: 42Mb L: 104/132 MS: 1 EraseBytes-
#36128817	REDUCE cov: 101 ft: 293 corp: 64/1890b lim: 4096 exec/s: 1062612 rss: 42Mb L: 14/132 MS: 2 ChangeByte-EraseBytes-
#36163908	REDUCE cov: 101 ft: 293 corp: 64/1885b lim: 4096 exec/s: 1033254 rss: 42Mb L: 9/132 MS: 1 EraseBytes-
#36284607	REDUCE cov: 101 ft: 293 corp: 64/1882b lim: 4096 exec/s: 1036703 rss: 42Mb L: 27/132 MS: 4 ChangeBit-CMP-EraseBytes-ChangeBinInt- DE: "\000\000"-
#36293939	REDUCE cov: 101 ft: 293 corp: 64/1881b lim: 4096 exec/s: 1036969 rss: 42Mb L: 26/132 MS: 2 ShuffleBytes-EraseBytes-
#36310786	REDUCE cov: 101 ft: 293 corp: 64/1880b lim: 4096 exec/s: 1037451 rss: 42Mb L: 25/132 MS: 2 ChangeByte-EraseBytes-
#37449024	REDUCE cov: 101 ft: 293 corp: 64/1879b lim: 4096 exec/s: 1040250 rss: 42Mb L: 4/132 MS: 3 EraseBytes-ChangeByte-CrossOver-
#37741030	REDUCE cov: 101 ft: 293 corp: 64/1878b lim: 4096 exec/s: 1048361 rss: 42Mb L: 8/132 MS: 1 EraseBytes-
#38373571	REDUCE cov: 101 ft: 305 corp: 65/1982b lim: 4096 exec/s: 1037123 rss: 42Mb L: 104/132 MS: 1 ShuffleBytes-
#42837365	REDUCE cov: 101 ft: 305 corp: 65/1981b lim: 4096 exec/s: 1044813 rss: 42Mb L: 4/132 MS: 4 CrossOver-PersAutoDict-ShuffleBytes-EraseBytes- DE: "\000\000"-
#44054417	NEW    cov: 101 ft: 306 corp: 66/2117b lim: 4096 exec/s: 1048914 rss: 42Mb L: 136/136 MS: 2 CrossOver-ChangeByte-
#44066113	REDUCE cov: 101 ft: 306 corp: 66/2114b lim: 4096 exec/s: 1049193 rss: 42Mb L: 133/133 MS: 1 EraseBytes-
#44432510	REDUCE cov: 101 ft: 306 corp: 66/2109b lim: 4096 exec/s: 1057916 rss: 42Mb L: 128/132 MS: 2 InsertByte-EraseBytes-
#44490042	REDUCE cov: 101 ft: 306 corp: 66/2107b lim: 4096 exec/s: 1034652 rss: 42Mb L: 19/132 MS: 2 ChangeBit-EraseBytes-
#45298408	REDUCE cov: 101 ft: 307 corp: 67/2235b lim: 4096 exec/s: 1053451 rss: 42Mb L: 128/132 MS: 1 ShuffleBytes-
#45925160	REDUCE cov: 101 ft: 307 corp: 67/2233b lim: 4096 exec/s: 1043753 rss: 42Mb L: 23/132 MS: 2 CrossOver-EraseBytes-
#45928857	REDUCE cov: 101 ft: 307 corp: 67/2232b lim: 4096 exec/s: 1043837 rss: 42Mb L: 22/132 MS: 2 PersAutoDict-EraseBytes- DE: "\021\000"-
#45930993	REDUCE cov: 101 ft: 307 corp: 67/2230b lim: 4096 exec/s: 1043886 rss: 42Mb L: 20/132 MS: 1 EraseBytes-
#45993999	REDUCE cov: 101 ft: 307 corp: 67/2229b lim: 4096 exec/s: 1045318 rss: 42Mb L: 19/132 MS: 1 EraseBytes-
#47507455	REDUCE cov: 101 ft: 307 corp: 67/2228b lim: 4096 exec/s: 1055721 rss: 42Mb L: 96/132 MS: 1 EraseBytes-
#50477667	REDUCE cov: 101 ft: 307 corp: 67/2227b lim: 4096 exec/s: 1051618 rss: 42Mb L: 18/132 MS: 2 ChangeBit-EraseBytes-
#58629916	REDUCE cov: 101 ft: 307 corp: 67/2226b lim: 4096 exec/s: 1046962 rss: 42Mb L: 10/132 MS: 4 EraseBytes-ChangeByte-CrossOver-PersAutoDict- DE: "\000\000"-
#58644547	REDUCE cov: 101 ft: 307 corp: 67/2225b lim: 4096 exec/s: 1047224 rss: 42Mb L: 9/132 MS: 1 EraseBytes-
#60748672	REDUCE cov: 101 ft: 307 corp: 67/2224b lim: 4096 exec/s: 1047390 rss: 42Mb L: 8/132 MS: 4 InsertByte-CopyPart-EraseBytes-CrossOver-
#64294561	REDUCE cov: 101 ft: 307 corp: 67/2221b lim: 4096 exec/s: 1037009 rss: 42Mb L: 16/132 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#67108864	pulse  cov: 101 ft: 307 corp: 67/2221b lim: 4096 exec/s: 1048576 rss: 42Mb
#67637575	REDUCE cov: 101 ft: 307 corp: 67/2205b lim: 4096 exec/s: 1040578 rss: 42Mb L: 78/132 MS: 4 ChangeBit-ChangeBit-EraseBytes-ChangeBit-
#81533840	REDUCE cov: 101 ft: 307 corp: 67/2204b lim: 4096 exec/s: 1045305 rss: 42Mb L: 20/132 MS: 5 PersAutoDict-EraseBytes-EraseBytes-CrossOver-ChangeBit- DE: "\000\000"-
#93621527	REDUCE cov: 101 ft: 307 corp: 67/2197b lim: 4096 exec/s: 1051927 rss: 42Mb L: 58/132 MS: 2 ChangeBinInt-EraseBytes-
#94942306	REDUCE cov: 101 ft: 307 corp: 67/2196b lim: 4096 exec/s: 1043322 rss: 42Mb L: 36/132 MS: 4 CopyPart-ChangeBinInt-EraseBytes-EraseBytes-
#94947407	REDUCE cov: 101 ft: 307 corp: 67/2194b lim: 4096 exec/s: 1043378 rss: 42Mb L: 34/132 MS: 1 EraseBytes-
#94947654	REDUCE cov: 101 ft: 307 corp: 67/2192b lim: 4096 exec/s: 1043380 rss: 42Mb L: 32/132 MS: 2 CopyPart-EraseBytes-
#95025680	REDUCE cov: 101 ft: 307 corp: 67/2191b lim: 4096 exec/s: 1044238 rss: 42Mb L: 31/132 MS: 1 EraseBytes-
#97294046	REDUCE cov: 101 ft: 307 corp: 67/2190b lim: 4096 exec/s: 1046172 rss: 42Mb L: 94/132 MS: 1 EraseBytes-
#111847399	REDUCE cov: 101 ft: 307 corp: 67/2163b lim: 4096 exec/s: 1045302 rss: 42Mb L: 67/132 MS: 3 EraseBytes-ChangeByte-EraseBytes-
#113509592	REDUCE cov: 101 ft: 307 corp: 67/2161b lim: 4096 exec/s: 1051014 rss: 42Mb L: 7/132 MS: 3 EraseBytes-InsertByte-CrossOver-
#113678118	REDUCE cov: 101 ft: 307 corp: 67/2160b lim: 4096 exec/s: 1052575 rss: 42Mb L: 6/132 MS: 1 EraseBytes-
#114432866	REDUCE cov: 101 ft: 307 corp: 67/2159b lim: 4096 exec/s: 1049842 rss: 42Mb L: 5/132 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000"-
#116561787	REDUCE cov: 101 ft: 311 corp: 68/2167b lim: 4096 exec/s: 1050106 rss: 42Mb L: 8/132 MS: 4 CopyPart-CopyPart-EraseBytes-CopyPart-
#122316170	REDUCE cov: 101 ft: 311 corp: 68/2166b lim: 4096 exec/s: 1054449 rss: 42Mb L: 44/132 MS: 3 ChangeBinInt-EraseBytes-ChangeBit-
#124192799	REDUCE cov: 101 ft: 311 corp: 68/2165b lim: 4096 exec/s: 1052481 rss: 42Mb L: 17/132 MS: 4 EraseBytes-ShuffleBytes-ShuffleBytes-ChangeBinInt-
#125792758	REDUCE cov: 101 ft: 311 corp: 68/2163b lim: 4096 exec/s: 1048272 rss: 42Mb L: 14/132 MS: 4 CopyPart-PersAutoDict-EraseBytes-ChangeBit- DE: "\024\000"-
#126614978	DONE   cov: 101 ft: 311 corp: 68/2163b lim: 4096 exec/s: 1046404 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\024" # Uses: 923661
"\377\377\377\377\377\377\377\022" # Uses: 922589
"\024\000\000\000\000\000\000\000" # Uses: 921201
"\024\000" # Uses: 945653
"\031\000\000\000\000\000\000\000" # Uses: 922624
"\001\000\000\000\000\000\000\013" # Uses: 922316
"\020\000\000\000" # Uses: 938859
"\030\000\000\000" # Uses: 937709
",\000\000\300" # Uses: 940339
"\015\000" # Uses: 944372
"\000\000\000\000\000\000\000\015" # Uses: 919558
"\021\000" # Uses: 938313
"\000\000" # Uses: 658738
###### End of recommended dictionary. ######
Done 126614978 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.C2tnCKJbRf corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.u1B25xbSWM corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\000\000\000\020" # Uses: 1286
"\002\003\275\377" # Uses: 1278
"\034\000\000\000" # Uses: 1259
"\002\000\000\000\000\000\000\200" # Uses: 1216
"&\001\000\000\000\000\000\000" # Uses: 1247
"\004\360" # Uses: 1219
"\377\377\377\377\377\377\377\006" # Uses: 1162
"\000\005" # Uses: 1186
"\002\000" # Uses: 1240
"\000\000\000\000\000\000\000\200" # Uses: 1095
"\025\000\000\000\000\000\000\000" # Uses: 1115
">\000\000\000" # Uses: 1164
"\200\377\377\377\377\377\377\370" # Uses: 1197
"\017\000" # Uses: 1140
"\376\377\377\377\377\377\377\017" # Uses: 1103
"\000\341\001\334" # Uses: 1155
"\004UUUUUUU" # Uses: 1082
"\000\000\000\000\000\000\000u" # Uses: 1049
"\032\000" # Uses: 1073
"\007\000\000\000\000\000\000\000" # Uses: 1027
"\001\001" # Uses: 1048
"\001\007" # Uses: 1038
"\022\000\000\000\000\000\000\000" # Uses: 1067
"\026\000\000\000" # Uses: 998
"\001\000\000\376" # Uses: 1010
"\016\000\000\000\000\000\000\000" # Uses: 947
"\000Q" # Uses: 958
"1\000\000\000\000\000\000\000" # Uses: 1038
"\013\000\000\000" # Uses: 964
"\000\205" # Uses: 971
"\376\377\377\377" # Uses: 915
"\021\000\000\000\000\000\000\000" # Uses: 941
"g\000\000\000\000\000\000\000" # Uses: 945
"\377\031" # Uses: 914
"\001#" # Uses: 868
"\377\030" # Uses: 907
"\370I\376\377" # Uses: 842
"\\\000\000\000" # Uses: 840
"-\000\000\000\000\000\000\000" # Uses: 870
"\001\021" # Uses: 868
"\357\377\377\377" # Uses: 801
"\013\000" # Uses: 820
"\000\000\000\000\000\000\001O" # Uses: 832
"R\003\000\000\000\000\000\000" # Uses: 786
"\000\000\000\000\000\000\0002" # Uses: 795
"\020\377\377\377\377\377\377\377" # Uses: 785
"\377\377\377\377\377\377\000\257" # Uses: 791
"\025\000" # Uses: 777
"\377\377\377\377\377\377\000f" # Uses: 768
"\0017" # Uses: 704
"\320\012\000\000\000\000\000\000" # Uses: 681
"\004\000\000\000\000\000\000\200" # Uses: 652
"\031\000\000\000\000\000\000\000" # Uses: 653
"\000\000\000\364" # Uses: 640
"\000X" # Uses: 521
"W\000" # Uses: 550
"\3209\000\000\000\000\000\000" # Uses: 496
"\016\000" # Uses: 501
"\000\000\000\000\000\000\0004" # Uses: 462
"P\000" # Uses: 452
"\306\000\000\000\000\000\000\000" # Uses: 407
"\001\000\000\016" # Uses: 397
"\001\000\000\000\000\000\000\007" # Uses: 362
"\004UUUUUUV" # Uses: 375
"\377\377\377\377\377\377\3778" # Uses: 335
"\001\000\000\000\000\000\000\017" # Uses: 315
"\000\000\000[" # Uses: 353
"\000\031" # Uses: 289
"\377\240\000\000" # Uses: 247
"\313\004\000\000\000\000\000\000" # Uses: 228
"\000\000\000\000\000\000\000\004" # Uses: 192
"\005\000" # Uses: 212
"\001\000\000\005" # Uses: 195
"\000\000\000\006" # Uses: 104
"\012\000\000\000" # Uses: 86
"\012\005\000\000\000\000\000\000" # Uses: 68
"\377\377\377\026" # Uses: 53
"\201\000\000\000\000\000\000\002" # Uses: 41
###### End of recommended dictionary. ######
Done 1889927 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.u1B25xbSWM corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.qRD3DdzcKe corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\007\007\003\007\007\007\007" # Uses: 304
"\004\000\000\000" # Uses: 361
"\036\000\000\000\000\000\000\000" # Uses: 316
"\037\037\037\037\037\037\037\037\037\037\037\037\037\037\037" # Uses: 298
"\002!" # Uses: 309
"\000\006" # Uses: 285
"~\000\000\000" # Uses: 324
"server" # Uses: 278
"\377\377\377\377\377\377\377\017" # Uses: 307
":status" # Uses: 304
"\377\177" # Uses: 283
"\016\016\016\016\016\016\016\016\016\017\016\016\016\016" # Uses: 278
"\001\000\000\016" # Uses: 306
"\026\000" # Uses: 257
"\377\377\377\377\377\377\377\005" # Uses: 231
"\000\000\000\003" # Uses: 285
"\005UUUUUUU" # Uses: 259
"\377\377\377\377\377\377\377f" # Uses: 267
"\377\377\377\022" # Uses: 250
"f\000\000\000" # Uses: 250
"\007\007\007\000\000\000\377" # Uses: 265
"\377\020" # Uses: 234
"\000\000\000W" # Uses: 247
"\010\000\000\000" # Uses: 270
"\000M0\303" # Uses: 229
"\377\250" # Uses: 230
"\007\007\007\375\377\377\377" # Uses: 218
"\377\377\377\377\377\377\377\004" # Uses: 221
"\001\035" # Uses: 204
"\244\377\377\377" # Uses: 193
"\001\252\252\252\252\252\252\252" # Uses: 207
" \377\377\377\377\377\377\377" # Uses: 175
"\000\000\000\000\000\000\000\015" # Uses: 161
"x\000" # Uses: 177
"\000\000\000\000\000\000\000\030" # Uses: 160
"\003\252\252\252\252\252\252\252" # Uses: 176
"\376\377\377\377\377\377\377\037" # Uses: 185
"\000\000\000\377\000\010\007" # Uses: 179
"\016\016\017\016\016\016\016\016\016\016\016\016\016\016" # Uses: 158
"wwwnexa\000\000\000\000\000\000\000\000" # Uses: 129
"\000\000\000\000\000\000\000\001" # Uses: 134
"\000\000\004\320" # Uses: 121
"\000\000\000\000\000\000\000\024" # Uses: 142
"\000\000\000\007\007\007\007" # Uses: 137
"\027\000\000\000\000\000\000\000" # Uses: 114
"\020\000\000\000" # Uses: 136
"\251\252\252\252\252\252\252\002" # Uses: 108
"\000\005" # Uses: 119
"\000\002" # Uses: 113
"\016\016\016\016\015\000)\000\000\000\000\000\016\016" # Uses: 83
"VUUUUUU\005" # Uses: 78
"7\000" # Uses: 95
"\000\000\007\007\007\007\007\000\000\000\000\000\000\000\000\000\004\000\000\000\000\000\000\000\000\007\0074\007\007\007\007\007\000\007\007\007\007\007\007" # Uses: 89
"\016\016\016\016\016\016\016\016\016\027\027\027\016\016" # Uses: 63
"\007\007\007\007\377\007\007" # Uses: 72
"\036\000\000\000" # Uses: 89
"\021\000\000\000\000\000\000\000" # Uses: 73
"\256\007\007\377\377\377\377" # Uses: 60
"\000\000\000\000\000\000\006\000" # Uses: 53
"\001\000\000\000\000\000\000\003" # Uses: 55
"\377\377\377\377\377\377\377\027" # Uses: 44
"\001\000\000u" # Uses: 54
"\007\007\007\0071\007~" # Uses: 46
"\000\000\000\000\000\000\000\003" # Uses: 59
"\302\017" # Uses: 39
"\001\000\000\014" # Uses: 39
"accept" # Uses: 36
"\007\007\007\007\000\000\000" # Uses: 37
"\0075\007\007\007\007\007" # Uses: 34
"\377\377\377\377\377\377\377\015" # Uses: 40
"\007\007\007\007\007\377\007" # Uses: 30
"\007\007\007\000\000\000\000" # Uses: 34
"\007\007\007\007\377\377\\" # Uses: 24
"\036\016\016\016\016\016\207\016\016\016\016\016\016\016" # Uses: 28
"!\000" # Uses: 12
"\031\000\000\000\000\000\000\000" # Uses: 5
"\016\016\036\016\016\016\016\016\016\016\016\016\016\016" # Uses: 2
"\001\000\000\000\000\000\006:" # Uses: 0
###### End of recommended dictionary. ######
Done 1531891 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.qRD3DdzcKe corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.jUQGQPDbCT corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\002\377S" # Uses: 1083
"\304\000\000\000\000\000\000\000" # Uses: 1038
"\000L\377\257" # Uses: 1080
"\377\377\377\377\377\377\377d" # Uses: 1077
"\000\000\000\000\000\000\000@" # Uses: 1049
"\000\011" # Uses: 1039
"\000\001\002\005" # Uses: 1039
"\022\000\000\000" # Uses: 988
"\037\000\000\000\000\000\000\000" # Uses: 1006
"\034\000" # Uses: 998
"-\003" # Uses: 1015
"\001\000\000\000\000\000\004;" # Uses: 1021
"\000\000\000\000\000\000\000K" # Uses: 998
"\001\000~\346" # Uses: 981
"\002\001\000\000\000\000\000\000" # Uses: 951
"\030\000" # Uses: 961
"\376\377\377\377\377\377\377\377" # Uses: 934
"\346\000" # Uses: 901
"\000\000" # Uses: 897
"K\000\000\000\000\000\000\000" # Uses: 893
"\371\000" # Uses: 894
"p\000\000\000\000\000\000\000" # Uses: 911
"\002\000\000\000" # Uses: 989
"\000\000\004\307" # Uses: 906
"I\004\000\000\000\000\000\000" # Uses: 821
"^\036\000\000" # Uses: 828
"\001\000\000\000\000\000\000\001" # Uses: 846
"\000\377\377\344" # Uses: 787
"\377\377\377\377\377\377\377\001" # Uses: 826
"\000\000)\373F\347\210\033" # Uses: 771
"\000\000\000\000\000\000\000\014" # Uses: 784
"\377st\000" # Uses: 768
"\377\257\377\335" # Uses: 742
"Q\001\000\000\000\000\000\000" # Uses: 714
"\000\000\000\011" # Uses: 728
"*\000\000\000\000\000\000\000" # Uses: 701
"\000\000\000\000\000\000\000\037" # Uses: 690
"(\307\307\000" # Uses: 708
"P\347{\000" # Uses: 671
"\377\006\377\306" # Uses: 678
"\377\017kN" # Uses: 667
"\003\000\000\000\000\000\000\000" # Uses: 588
"\000o" # Uses: 572
"\023\000\000\000\000\000\000\000" # Uses: 595
"\005\000\000\000\000\000\000\000" # Uses: 611
"\000\000\003\031" # Uses: 600
"7\004\000\000\000\000\000\000" # Uses: 584
"\377\377\377\377\377\377\002\300" # Uses: 582
"\000\246" # Uses: 547
"\007\000\000\000\000\000\000\000" # Uses: 554
"\273n\010\000" # Uses: 523
"\000\000\000\000\000\000\000\342" # Uses: 543
"\377\377\377\377\377\377\000*" # Uses: 504
"TUUUUUU\005" # Uses: 469
"\236\017\000\000\000\000\000\000" # Uses: 476
"\016\000" # Uses: 496
"\274\001\000\000\000\000\000\000" # Uses: 446
"\000\000\000\023" # Uses: 430
"\377\377\377\377\377\377\377\011" # Uses: 447
"\000\364\364{" # Uses: 390
"\020\377\377\377\377\377\377\377" # Uses: 383
"\351\002" # Uses: 359
"\211\001\001\000" # Uses: 339
"\011\252\252\252\252\252\252\252" # Uses: 296
"\000\000\000\000\000\000\000\012" # Uses: 301
"\000\000\000\000\000\000\000\001" # Uses: 301
"\324\377\000\000" # Uses: 277
"\023PQ\000" # Uses: 306
"\004\000\000\000" # Uses: 243
"\020\000\000\000\000\000\000\000" # Uses: 218
"\377\377\002\020" # Uses: 195
"\033\000\000\000\000\000\000\000" # Uses: 160
"\000\236\236U" # Uses: 89
"\232\000\000\000" # Uses: 67
"\272\377\003\000" # Uses: 36
"\001\377\372\212" # Uses: 22
"\001\000\000\007" # Uses: 19
"\200\000\000\000\000\000\000\000" # Uses: 13
###### End of recommended dictionary. ######
Done 1849663 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.jUQGQPDbCT corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.tWoKXTW5DT corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\376\000\000\000" # Uses: 579
"P\000\000\000" # Uses: 540
"\015)\000\000" # Uses: 578
"UnknownFramePayload 5" # Uses: 539
"\001\001" # Uses: 624
"\240\000\000\000\000\000\000\000" # Uses: 604
"\377\377\377\377\377\377\377\006" # Uses: 566
"UnknownFramePayload 8" # Uses: 572
"\000\000\000\000\000\000\000\001" # Uses: 549
"\000\000\020\004" # Uses: 600
"\001\252\252\252\252\252\252\253" # Uses: 582
"\001\000\000\000\000\000\000w" # Uses: 569
"\332\001" # Uses: 539
"\"\000\000\000" # Uses: 500
"\323\012\000\000\000\000\000\000" # Uses: 561
"\377\377\010\023" # Uses: 534
"\004\000\000\000" # Uses: 546
",\027" # Uses: 511
",\266" # Uses: 515
"\001\000\000\000\000\000\000\030" # Uses: 528
"Q\000\000\000\000\000\000\000" # Uses: 489
"\000\000\000\000\000\000\0006" # Uses: 514
"\367\000\000\000" # Uses: 518
"\015\000\000\000\000\000\000\000" # Uses: 511
"\000\000\000\000\000\000\0000" # Uses: 456
"\001\000\000\000\000\000\0029" # Uses: 496
"_\003\000\000\000\000\000\000" # Uses: 508
"\001\000\000\000\000\000\011\201" # Uses: 472
"\377\377\377\377\377\377\377f" # Uses: 438
"\000\000\000\000\000\000\0017" # Uses: 423
"\026\000\000\000" # Uses: 418
"\020\377\377\377\377\377\377\377" # Uses: 372
"\000\000\0156" # Uses: 396
"\016d" # Uses: 410
"\001\000\000\000\000\000\000\307" # Uses: 365
"L\000" # Uses: 422
"<\000\000\000\000\000\000\000" # Uses: 380
"\024\000\000\000\000\000\000\000" # Uses: 411
"=\000\000\000\000\000\000\000" # Uses: 427
"\000\000\000\031" # Uses: 335
"\007\000\000\000" # Uses: 339
"\001\000\000\245" # Uses: 374
"\000\025" # Uses: 364
"c\000\000\000\000\000\000\000" # Uses: 309
"J\000\000\000" # Uses: 303
"\001\000\000\000\000\000\000T" # Uses: 341
"\012'\000\000" # Uses: 313
"\361\002" # Uses: 299
"\001\000\000\000\000\000\001H" # Uses: 300
"\000\000\001\000" # Uses: 308
"\001\000\002\372" # Uses: 262
"\001\000\000\000\000\000C\374" # Uses: 297
"\335\001\000\000\000\000\000\000" # Uses: 269
"d\000\000\000\000\000\000\000" # Uses: 266
"|+\000\000" # Uses: 258
"\001\000\000\000\000\000\002\025" # Uses: 237
"\000\000\000\000\000\000\000\237" # Uses: 234
"\377\377\377\377\377\377\377\033" # Uses: 245
"#\242" # Uses: 264
"\000\000\000\007" # Uses: 224
"\005\000" # Uses: 196
"\001\000\000\000\000\000\000 " # Uses: 195
"\000\000\000\027" # Uses: 199
"\000\000\000\000\000\000\001\026" # Uses: 208
"\377:" # Uses: 165
"\333\005" # Uses: 155
"\377\377\377\024" # Uses: 187
"4\000\000\000" # Uses: 125
"\001\000!\312" # Uses: 116
"\035\000\000\000\000\000\000\000" # Uses: 66
"\024\000\000\000" # Uses: 50
"\001\000\005\353" # Uses: 38
"\377\377\377\005" # Uses: 34
"\230\023" # Uses: 30
"\001\000\003\032" # Uses: 26
"UnknownFramePayload 2" # Uses: 32
"\214\000\000\000\000\000\000\000" # Uses: 16
"\253\011\000\000\000\000\000\000" # Uses: 8
###### End of recommended dictionary. ######
Done 3270777 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.tWoKXTW5DT corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.nCYrQYCSPh corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#13152906	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131529 rss: 42Mb L: 328/2385 MS: 5 CopyPart-ChangeByte-ChangeBit-PersAutoDict-EraseBytes- DE: "\004\005"-
#13201536	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 130708 rss: 42Mb L: 97/2385 MS: 5 CopyPart-ChangeBinInt-ChangeASCIIInt-ChangeBit-EraseBytes-
#13220168	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 130892 rss: 42Mb L: 42/2385 MS: 2 EraseBytes-ChangeASCIIInt-
#13247280	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131161 rss: 42Mb L: 262/2385 MS: 2 PersAutoDict-EraseBytes- DE: "\000U"-
#13315601	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 130545 rss: 42Mb L: 98/2385 MS: 1 EraseBytes-
#13637347	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131128 rss: 42Mb L: 1307/2385 MS: 1 EraseBytes-
#13642418	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131177 rss: 42Mb L: 758/2385 MS: 1 EraseBytes-
#13701456	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131744 rss: 42Mb L: 16/2385 MS: 3 ChangeBit-InsertByte-EraseBytes-
#13714524	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131870 rss: 42Mb L: 26/2385 MS: 3 ChangeASCIIInt-ChangeBinInt-EraseBytes-
#13720840	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131931 rss: 42Mb L: 129/2385 MS: 1 EraseBytes-
#13737951	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 132095 rss: 42Mb L: 97/2385 MS: 1 EraseBytes-
#13813617	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131558 rss: 42Mb L: 96/2385 MS: 1 EraseBytes-
#13945334	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 131559 rss: 42Mb L: 1305/2385 MS: 2 ChangeBinInt-EraseBytes-
#14163732	REDUCE cov: 133 ft: 572 corp: 160/16Kb lim: 4096 exec/s: 132371 rss: 42Mb L: 157/2385 MS: 3 InsertByte-CopyPart-EraseBytes-
#14439790	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 132475 rss: 42Mb L: 19/2385 MS: 3 CopyPart-ShuffleBytes-CopyPart-
#14458218	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131438 rss: 42Mb L: 15/2385 MS: 3 ChangeASCIIInt-EraseBytes-InsertByte-
#14459395	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131449 rss: 42Mb L: 174/2385 MS: 2 InsertByte-EraseBytes-
#14494276	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131766 rss: 42Mb L: 1772/2385 MS: 1 EraseBytes-
#14596603	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131500 rss: 42Mb L: 328/2385 MS: 2 CopyPart-EraseBytes-
#14615754	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131673 rss: 42Mb L: 91/2385 MS: 1 EraseBytes-
#14652291	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 132002 rss: 42Mb L: 173/2385 MS: 2 EraseBytes-CopyPart-
#14691354	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 132354 rss: 42Mb L: 11/2385 MS: 3 ChangeBit-InsertByte-EraseBytes-
#14732097	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131536 rss: 42Mb L: 51/2385 MS: 3 ChangeByte-ShuffleBytes-EraseBytes-
#14887758	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131750 rss: 42Mb L: 437/2385 MS: 1 EraseBytes-
#15331140	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 132165 rss: 42Mb L: 64/2385 MS: 2 ChangeBit-EraseBytes-
#15403331	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131652 rss: 42Mb L: 33/2385 MS: 1 EraseBytes-
#15575038	REDUCE cov: 133 ft: 573 corp: 161/16Kb lim: 4096 exec/s: 131991 rss: 42Mb L: 160/2385 MS: 2 ChangeByte-EraseBytes-
#15648458	REDUCE cov: 133 ft: 574 corp: 162/16Kb lim: 4096 exec/s: 131499 rss: 42Mb L: 25/2385 MS: 5 CrossOver-ChangeBinInt-ShuffleBytes-CrossOver-CopyPart-
#15781819	REDUCE cov: 133 ft: 574 corp: 162/16Kb lim: 4096 exec/s: 131515 rss: 42Mb L: 431/2385 MS: 1 EraseBytes-
#15889389	DONE   cov: 133 ft: 574 corp: 162/16Kb lim: 4096 exec/s: 131317 rss: 42Mb
###### Recommended dictionary. ######
"\000\000" # Uses: 35918
"\377\377\377\377\377\377\377\377" # Uses: 34572
"\377\377\377\377\377\377\377\000" # Uses: 34218
"\002\000\000\000\000\000\000\000" # Uses: 34449
"\000\000\000\000\000\000\000\036" # Uses: 34294
"\377\377" # Uses: 36093
"\032\000" # Uses: 35472
"\001\000" # Uses: 35926
"\022\000" # Uses: 35500
"\377\377\377\377" # Uses: 35982
"\000\000\000\000\000\000\000\010" # Uses: 34140
"\001@\000\000\000\000\000\000" # Uses: 34242
"\000\000\000\000\000\000\000\000" # Uses: 34263
"\003\000" # Uses: 35588
"\000\010" # Uses: 35489
"=\000" # Uses: 35074
"\377\377\377\377\377\377\236\356" # Uses: 33696
"\377\377\377\377\377\377\377|" # Uses: 33662
"\021\000" # Uses: 35222
"\001\000\000\000\000\000\000\005" # Uses: 33694
"\000U" # Uses: 35223
"\001\017" # Uses: 34633
"\300\376\377\377" # Uses: 34408
"\000\001" # Uses: 35115
"\005\000\000\000" # Uses: 34391
"(\000\000\000" # Uses: 34339
"\000\000\000\000" # Uses: 34180
"\001\000\000\000" # Uses: 34065
"\017\000\000\000\000\000\000\000" # Uses: 32987
"\377\377\377\377\377\003fp" # Uses: 32128
"@\001\000\000\000\000\000\000" # Uses: 32024
"\004\000\000\000" # Uses: 31681
"o\000\000\000\000\000\000\000" # Uses: 29937
"\004\005" # Uses: 28240
"\001\000\000\000\000\000\000U" # Uses: 26755
"\377\377\377\177\000\000\000\000" # Uses: 26532
"\000\000\000\006" # Uses: 22284
"\001[" # Uses: 20705
"\001\000\000\000\000\000\000@" # Uses: 19004
"\203\000" # Uses: 19512
"\000\000\000\000\000\000\000\016" # Uses: 18149
"\377\377\377\377\377\377\377#" # Uses: 17097
"\211\000\000\000" # Uses: 16798
"\377;" # Uses: 16317
"\001|" # Uses: 11229
"\014\000\000\000" # Uses: 10914
"\377l" # Uses: 7115
###### End of recommended dictionary. ######
Done 15889389 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.nCYrQYCSPh corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.QkFsSrdNY9 corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"tran" # Uses: 318
"cont" # Uses: 314
"conn-enco+" # Uses: 296
"uricate" # Uses: 304
"\000\000\377\216" # Uses: 272
"&pro" # Uses: 279
"\000\000\000\000\000\000\000\006" # Uses: 308
"\034\000" # Uses: 258
"eength" # Uses: 267
"\000\000\000\035" # Uses: 281
"conicat" # Uses: 270
"\377\377\377\307" # Uses: 278
"\377\377\377\377\377\377\377\037" # Uses: 274
"pt-orau" # Uses: 250
"cate" # Uses: 273
"poyrx-authenticate" # Uses: 252
"\377\377\377\221" # Uses: 250
"7\317\3633" # Uses: 251
"%ro" # Uses: 222
"\377\033" # Uses: 259
"\377\020" # Uses: 243
"\000\000\000d" # Uses: 267
"cote" # Uses: 252
"\377\377\377\377\377\377\377\014" # Uses: 223
"cntait" # Uses: 235
"\222\377\377\377" # Uses: 227
"co" # Uses: 246
"\000r" # Uses: 243
"proxy-" # Uses: 235
"conica" # Uses: 239
"content-lh" # Uses: 221
"/\001" # Uses: 229
"\377\377\377\003" # Uses: 229
"co~tent-lergth" # Uses: 218
"content-lengt-" # Uses: 217
"ntticate" # Uses: 199
"co~content%length" # Uses: 211
"contetent-lerg" # Uses: 188
"gth" # Uses: 212
"pro" # Uses: 199
"\011\252\252\252\252\252\252\252" # Uses: 184
"\376\377\377\221" # Uses: 182
"\263\003\236\216" # Uses: 172
"\303\345\241j" # Uses: 168
"\000\000\000\000\000\000\000\001" # Uses: 173
"tricate" # Uses: 165
"proyzauthent" # Uses: 176
"\010\000\000\000\000\000\000\000" # Uses: 156
"\000\000\000\000\000\000\002\346" # Uses: 159
"content." # Uses: 171
"\001\000\000\001" # Uses: 139
"\012\252\252\252\252\252\252\252" # Uses: 172
"C\003\000\000\000\000\000\000" # Uses: 136
"%roxy-authentic" # Uses: 168
"\343\023\250(" # Uses: 139
"\000\000\000\004" # Uses: 119
"coni" # Uses: 148
"triquco~content%l" # Uses: 129
"content-le|||||||||||||||||||||ngth" # Uses: 139
"trica" # Uses: 126
"hzhttoxy" # Uses: 140
"sev-cookie" # Uses: 99
"coent.le" # Uses: 92
"\201\000\000\000\000\000\000\000" # Uses: 100
"\006\000\000\000" # Uses: 92
"oxy-axt" # Uses: 68
"\036\000\000\000\000\000\000\000" # Uses: 85
"coticatu" # Uses: 70
"cot" # Uses: 78
"ntticat" # Uses: 53
"set-co8oki`" # Uses: 45
"proxset-cokieteyu" # Uses: 61
"\001\003" # Uses: 36
"\013\000" # Uses: 19
"%ropxy-authent" # Uses: 17
"\004\000\000\000\000\000\000\000" # Uses: 10
"\377\377\377\377\377\377\377\004" # Uses: 8
"ocantent-lergt" # Uses: 9
###### End of recommended dictionary. ######
Done 1531325 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.QkFsSrdNY9 corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.yDiszkQ0W9 corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"0enton031 2=\344\366\374" # Uses: 1231
"\377\377\377\035" # Uses: 1282
"h.ttt://fo\034$\002\323\002\002.1oo:\340n" # Uses: 1239
"\377\377\377\377\377\377\003i" # Uses: 1175
"ocation:nt-Ld:" # Uses: 1219
"\377\377\377\003" # Uses: 1209
"-\0131" # Uses: 1237
"-Len4\001h" # Uses: 1201
"`hp://fe." # Uses: 1128
"Wt-Ld:" # Uses: 1113
"ptth :\374\351" # Uses: 1146
".\001\000\000" # Uses: 1171
"\002\204" # Uses: 1109
"\264hC" # Uses: 1071
"w\000\000\000\000\000\000\000" # Uses: 1030
"\001\000\0014" # Uses: 1094
"\013    \002" # Uses: 999
"5\001" # Uses: 1022
"-444444444/4Cnt\216ent-Length:-444444444/4C::L" # Uses: 854
".pflo'" # Uses: 963
"Pransfer-Encouuu\244\244\244\244\244\244\244\244 b" # Uses: 865
"\000\000\000\000\000\000\000\013" # Uses: 899
"nt-Ld:ation:nt-Ld:" # Uses: 895
"\013    2" # Uses: 905
"n0" # Uses: 894
"\377\377\377\377\377\377\377\353" # Uses: 897
"hC99999999999999999999999999989999999999999999999999999999999999" # Uses: 711
"Transfer-Encouuu\244\244\244\244\244\244\244\244 b" # Uses: 779
"\254\205ansfer-Encouuu\244\244\244\244\244\244\244\244 b" # Uses: 847
"\250ea%" # Uses: 829
"2\001" # Uses: 838
"-LenH~\027" # Uses: 712
"\322\007" # Uses: 775
"2h.pn:" # Uses: 717
"\377\377\377\377\377\377\007\011" # Uses: 628
"h.\224\224,\377.\3770" # Uses: 642
"\020\250\2647" # Uses: 627
"\244#\000\000" # Uses: 601
"T\332ansfer-Encouuu" # Uses: 616
"21" # Uses: 585
"e ding:nd: 81o" # Uses: 479
"h\336ttt\002.1oo:\340n" # Uses: 484
"8\001\000\000" # Uses: 470
"\377\377\377\377\377\377\377\017" # Uses: 483
"[\002\000\000" # Uses: 461
"h.ttt\002.1oo:\340n" # Uses: 433
"\377\377\377\377\377\377\377\377on:zh.\034\034ation:\377\377\377\377\377\377\373\377on'zh.\034\034\034o\344\366\374" # Uses: 424
"\002Z" # Uses: 448
"Transfer-Encouuu" # Uses: 418
"e ding:n:/: xL" # Uses: 430
"Transfer-Enco1uu\244\244\244\244\244\244\244\244 b" # Uses: 377
"Z\002\000\000" # Uses: 420
"\217\003" # Uses: 434
"\377\377\377\377\377\377\377\204" # Uses: 398
"`ransfer-Encouuu" # Uses: 378
"1e" # Uses: 399
"1ey=" # Uses: 364
"\0004" # Uses: 340
"1ea\332" # Uses: 341
"encodin" # Uses: 242
"Transfer-\025ncouuu" # Uses: 215
"t1" # Uses: 219
"\022jC" # Uses: 211
"Transfer-Encouuu\244\244\244\244L\244\244\244 b" # Uses: 214
":n:" # Uses: 232
"4\001\000\000" # Uses: 214
"\014\000\000\000\000\000\000\000" # Uses: 207
"Transfer-Enco,uu" # Uses: 178
"\377\377\006\321" # Uses: 185
"^!" # Uses: 177
"w\267\024f" # Uses: 148
"\022hC\026" # Uses: 166
"th.t T\002.1oo:\340n" # Uses: 135
"zh" # Uses: 95
"ho:" # Uses: 77
"*o:" # Uses: 25
"\024\000\000\000\000\000\000\000" # Uses: 11
"nt-" # Uses: 4
###### End of recommended dictionary. ######
Done 3636726 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.yDiszkQ0W9 corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.gii0AeSrZ9 corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"98\376\377\377\377" # Uses: 1262
"98eep-ali" # Uses: 1211
"\001\000\000\011" # Uses: 1273
"\217\376\377\377" # Uses: 1169
"\270~\035S" # Uses: 1121
"\2524" # Uses: 1134
"0 14 O\265\362\365/1.1 200 OK" # Uses: 1080
"\213N6\376" # Uses: 1002
" \030\016\321" # Uses: 1068
"\006\000\000\000\000\000\000\000" # Uses: 1108
"\001\003" # Uses: 1014
"\000\000\000\000\000\002v\256" # Uses: 1122
"97" # Uses: 993
"M\335\036(" # Uses: 1050
"\377\377\377\377\377\377\377\026" # Uses: 1015
"\377\377\377\377\377\377\377\004" # Uses: 1084
"\000\000\000\022" # Uses: 1000
"$$$$$$$$$$$$$$$$$$$$$ 8" # Uses: 912
"\314\3622:\315\315\315\315\315\315" # Uses: 1001
"98" # Uses: 1008
"+          ve" # Uses: 981
"\377\000" # Uses: 902
"\300m.\326" # Uses: 928
"\011YS\353" # Uses: 954
"\022\000" # Uses: 976
"\002\000" # Uses: 892
"0\000\000\000\000\000\000\000" # Uses: 860
"\244$$$$$$OK" # Uses: 823
"\"\317\003\353" # Uses: 832
"$$$`\264T\312" # Uses: 874
"\234\377\377\377" # Uses: 876
"$$$$$$$$$$$$$ 2" # Uses: 766
"\377\377\377\377\377\377\377\031" # Uses: 785
"\001\000\000\000\000\000\000\020" # Uses: 766
"\377\377\377\377\377\377\377?" # Uses: 779
"4yee" # Uses: 758
"\377\377\377\377\377\377\377\011" # Uses: 715
"\263\014\177\344" # Uses: 701
"\002\000\000\000\000\000\000\000" # Uses: 689
"\377\377\377\377\377\377\377&" # Uses: 726
"\001\000\000\000" # Uses: 688
"\377\377\376\233" # Uses: 709
"\003\000\000\000" # Uses: 684
"th:4n: th:8no" # Uses: 615
"\377\377\377\377\377\377\377>" # Uses: 690
"\010\010th:\010\010\010" # Uses: 683
"9d" # Uses: 593
"$$$$$" # Uses: 590
"\001\000\000\022" # Uses: 506
"2a 2-" # Uses: 553
"4\017" # Uses: 568
"\025\311\007\214" # Uses: 491
"$&$$$" # Uses: 475
"8;" # Uses: 495
"\013\013\013\013\013\013\013\013\013\013\013\011\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\011\013\013\013\013\013\013\013 0OK" # Uses: 431
"\377\377\377\377\377\377\377\017" # Uses: 428
"0\276\206h" # Uses: 403
"aQCh" # Uses: 421
"\377\377\377\377\377\377\001\220" # Uses: 379
"002 0 O:" # Uses: 386
"\377\377\377\377\377\377\377\177" # Uses: 406
"\001\005" # Uses: 387
"\244$$$$" # Uses: 348
"\366l\304\364" # Uses: 313
"+\323\251\014" # Uses: 319
"\314\3622:\315\315\315\315.1 200 OK" # Uses: 326
"4;" # Uses: 313
"0 200 O:" # Uses: 276
"\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\013\0133" # Uses: 235
"5;" # Uses: 160
"\007\000" # Uses: 159
"\234\376\377\377" # Uses: 106
"1:" # Uses: 108
"\001\000\000\000\000\000\001\217" # Uses: 80
"\001\000\000\000\000\000\000\027" # Uses: 40
"\377\377\377\010" # Uses: 19
"\001\000\000h" # Uses: 1
"\013\013\013\013\013\013                                                         \010" # Uses: 0
###### End of recommended dictionary. ######
Done 2287753 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.gii0AeSrZ9 corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.oN0LLotBJK corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\000\000" # Uses: 67257
"\007\000\000\000\000\000\000\000" # Uses: 67704
"\002\000\000\000\000\000\000\000" # Uses: 67359
"\377\377\377\377" # Uses: 67515
"=\000\000\000\000\000\000\000" # Uses: 67509
"\000\000\000\000" # Uses: 67855
"\004\000\000\000\000\000\000\000" # Uses: 67739
"\000\000" # Uses: 67488
"\001\000\000\000\000\000\000\001" # Uses: 67640
"\006\000\000\000\000\000\000\000" # Uses: 67584
"\001\000\000\000\000\000\000\377" # Uses: 67403
"\010\000\000\000\000\000\000\000" # Uses: 67966
"\003\000\000\000\000\000\000\000" # Uses: 67244
"\000\000\000\000\000\000\000\377" # Uses: 67611
"\017\000\000\000\000\000\000\000" # Uses: 66989
"\001\000\000\000\000\000\000J" # Uses: 67460
"\377\377\377\377\377\377\377\377" # Uses: 67118
"\000\000\000\000\000\000\0001" # Uses: 67146
"\377\377\377\377\377\003\034\225" # Uses: 67371
"\001\000\000\000" # Uses: 67671
"\001\000\000\000\000\000\000\000" # Uses: 67030
"\001\000\000\000\000\000\000t" # Uses: 67448
"\005\000\000\000\000\000\000\000" # Uses: 67194
"\377\377\377\377\377\377\377m" # Uses: 66806
"`\000\000\000\000\000\000\000" # Uses: 66623
"\001\000\000\000\000\000\000\034" # Uses: 66262
"\001\000\000\000\000\000\000\014" # Uses: 66272
")&\002\000\000\000\000\000" # Uses: 65675
"8\000\000\000\000\000\000\000" # Uses: 65961
"\022\000\000\000\000\000\000\000" # Uses: 65298
"\000\000\000\276" # Uses: 65538
"\376\377\377\273" # Uses: 65554
"ghromium.org" # Uses: 62833
"\274\377\377\377" # Uses: 65486
"f\000" # Uses: 65325
"\005\000" # Uses: 64919
"\010\000" # Uses: 64709
"\001\000\000\000\000\000\000\004" # Uses: 64050
"\363\000\000\000" # Uses: 64128
"\023\000\000\000\000\000\000\000" # Uses: 63611
"\007\000" # Uses: 63929
"\001\000\000\000\000\000\000." # Uses: 63143
"chromium.o\003g" # Uses: 60235
"\001\000\000b" # Uses: 62880
"\000\010" # Uses: 63115
"ba\362" # Uses: 62671
"\010\010\010\010" # Uses: 62448
"\002\001\000\000\000\000\000\000" # Uses: 61666
"\377\377\377\000" # Uses: 62090
"\212\000" # Uses: 61461
"bar" # Uses: 61597
"\000'" # Uses: 61230
"\377\377\377\377\377\377\377\001" # Uses: 61213
"\000\000\002\000\000" # Uses: 61061
"\027\010\010\010" # Uses: 60807
"V\000\000\000\000\000\000\000" # Uses: 59108
"\010\002\000\000" # Uses: 59591
"\223\377\377\377" # Uses: 58909
"\001\017" # Uses: 57815
"hmrcoium.org" # Uses: 55254
"\000\001\000\000\000\000\000\000" # Uses: 58022
"\371\377\377\377" # Uses: 54765
"fov" # Uses: 53289
"\377\010" # Uses: 49039
"\037\000" # Uses: 48115
"\025\000\000\000\000\000\000\000" # Uses: 46910
"foo" # Uses: 45496
"\000\000\000\000\000\000\000\002" # Uses: 45241
"\001\000\000V" # Uses: 45166
"\001\000\000\000\000\000\000:" # Uses: 41468
"chromium.org" # Uses: 38144
"\000\000\000\000\000\000\000\010" # Uses: 36976
"\002\000" # Uses: 33999
"\001)" # Uses: 33394
"\377\377\377\377\377\377\377\005" # Uses: 22386
"\001\000\000\000\000\000\000\025" # Uses: 16565
"\001\000\000[" # Uses: 12663
"\001\000\000\000\000\000\000\015" # Uses: 1963
###### End of recommended dictionary. ######
Done 53424193 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.oN0LLotBJK corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.L9PYAoSuCP corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\000\177\377\377\377" # Uses: 1933
"Not\357\277\275Af" # Uses: 1845
"NootAfi" # Uses: 1870
"\001\000\000\000\000\000\001#" # Uses: 1800
"K\000\000\000\000\000\000\000" # Uses: 1843
"\377\377\377\030" # Uses: 1840
"NoovAfter" # Uses: 1870
"\014\000" # Uses: 1815
"NotAfte" # Uses: 1804
"\312\314\314\014" # Uses: 1903
"\377\377\377\357" # Uses: 1840
"\000\000\000\275" # Uses: 1809
"\377\377(\264C\325\012\250" # Uses: 1739
"\372\377\377\377" # Uses: 1757
"\030\000\000\000\000\000\000\000" # Uses: 1687
"Teq" # Uses: 1761
"NoAfte" # Uses: 1783
"NoteAftr" # Uses: 1629
"\377\377\377\377\377\377\377\012" # Uses: 1681
"\377\377\373\232" # Uses: 1684
"@nt" # Uses: 1729
"appName" # Uses: 1685
"Blo" # Uses: 1637
"Ble" # Uses: 1613
"NotAfqueV" # Uses: 1533
"NootAfte" # Uses: 1496
"4\000" # Uses: 1648
"Aft" # Uses: 1654
"\200\000\000\000\000\000\000\000" # Uses: 1520
"\262\004\000\000\000\000\000\000" # Uses: 1514
"Seque`nc" # Uses: 1547
"q\376\377\377" # Uses: 1594
"NootVer" # Uses: 1533
"No" # Uses: 1650
"NootA" # Uses: 1558
":lock" # Uses: 1520
"\021\000\000\000\000\000\000\000" # Uses: 1442
"\375\377\377\377" # Uses: 1432
"\006\344\371\377" # Uses: 1359
"\001\000\000\000\000\015\371\313" # Uses: 1294
"\313\314\314\014" # Uses: 1278
"\376\377\377\377\377\377\377\177" # Uses: 1275
"\377\377\377\376" # Uses: 1241
"3\322\000\000" # Uses: 1246
"Seque`nce" # Uses: 1171
"]," # Uses: 1238
"Cw" # Uses: 1226
"No]tAfteLLL" # Uses: 1078
"NootApe" # Uses: 1094
"shon" # Uses: 899
"\377\377\377\377\377\377\377\350" # Uses: 934
"\377\377\377\017" # Uses: 986
"%\000\000\000\000\000\000\000" # Uses: 800
"0\000" # Uses: 848
":loc" # Uses: 704
"\000\000\000\017" # Uses: 576
"\000\000\000\000\000\000\000\030" # Uses: 525
"\262\000\000\000\000\000\000\000" # Uses: 499
"\357\277\275Ble" # Uses: 522
"@@le" # Uses: 463
"\017\000" # Uses: 458
"M\000\000\000" # Uses: 467
"No]tAft" # Uses: 400
"}\027=\000" # Uses: 403
"NotAfr" # Uses: 331
"\377\000" # Uses: 313
"Nooter" # Uses: 300
"Woot" # Uses: 208
"\001\000\000\000\000\000\001\252" # Uses: 167
"CtT" # Uses: 166
"L\000\000\000\000\000\000\000" # Uses: 166
"NcVerser" # Uses: 146
"\377\377\377\377(\213R}" # Uses: 153
"Noot(V" # Uses: 140
"NootAft" # Uses: 162
"No]" # Uses: 121
"\353\377\377\377" # Uses: 59
"sion%" # Uses: 58
###### End of recommended dictionary. ######
Done 5178215 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.L9PYAoSuCP corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.SJSAABDR7y corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#386588	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 64431 rss: 42Mb L: 211/1600 MS: 1 EraseBytes-
#388855	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 64809 rss: 42Mb L: 150/1600 MS: 2 ChangeBinInt-EraseBytes-
#398112	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 66352 rss: 42Mb L: 143/1600 MS: 2 ChangeByte-EraseBytes-
#400494	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 66749 rss: 42Mb L: 125/1600 MS: 2 CrossOver-EraseBytes-
#403036	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 67172 rss: 42Mb L: 121/1600 MS: 2 ChangeByte-EraseBytes-
#408800	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 68133 rss: 42Mb L: 119/1600 MS: 4 PersAutoDict-ChangeBinInt-CrossOver-EraseBytes- DE: "\377\377\377\377\377\377\377\036"-
#434501	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 62071 rss: 42Mb L: 96/1600 MS: 1 EraseBytes-
#524288	pulse  cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 65536 rss: 42Mb
#557851	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 61983 rss: 42Mb L: 578/1600 MS: 5 EraseBytes-CopyPart-ChangeASCIIInt-CrossOver-CMP- DE: "\377\377(\374\036Z4\204"-
#998214	REDUCE cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 62388 rss: 42Mb L: 96/1600 MS: 3 ShuffleBytes-EraseBytes-CMP- DE: "\356\377\377\377"-
#1048576	pulse  cov: 187 ft: 591 corp: 96/26Kb lim: 4096 exec/s: 61680 rss: 42Mb
#1131473	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 62859 rss: 42Mb L: 241/1600 MS: 4 ChangeASCIIInt-CrossOver-CopyPart-InsertByte-
#1133141	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 62952 rss: 42Mb L: 97/1600 MS: 3 EraseBytes-CopyPart-PersAutoDict- DE: "X\000\000\000\000\000\000\000"-
#1142409	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 63467 rss: 42Mb L: 196/1600 MS: 3 ChangeByte-ChangeASCIIInt-EraseBytes-
#1154491	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 60762 rss: 42Mb L: 123/1600 MS: 2 CopyPart-EraseBytes-
#1172333	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 61701 rss: 42Mb L: 119/1600 MS: 2 InsertByte-EraseBytes-
#1183628	REDUCE cov: 187 ft: 592 corp: 97/26Kb lim: 4096 exec/s: 62296 rss: 42Mb L: 576/1600 MS: 5 CopyPart-ShuffleBytes-CrossOver-ChangeBinInt-EraseBytes-
#1184699	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 62352 rss: 42Mb L: 96/1600 MS: 1 ChangeBit-
#1199699	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 63142 rss: 42Mb L: 1216/1600 MS: 5 InsertByte-ChangeASCIIInt-ChangeASCIIInt-ShuffleBytes-EraseBytes-
#1260305	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 60014 rss: 42Mb L: 115/1600 MS: 1 EraseBytes-
#1275533	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 60739 rss: 42Mb L: 113/1600 MS: 3 ChangeByte-CMP-EraseBytes- DE: "\377\017"-
#1415595	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 58983 rss: 42Mb L: 99/1600 MS: 2 ShuffleBytes-EraseBytes-
#1496944	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 59877 rss: 42Mb L: 131/1600 MS: 4 CMP-InsertByte-ChangeByte-EraseBytes- DE: "\000\000\000\000\000\000\000\001"-
#1505204	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 60208 rss: 42Mb L: 128/1600 MS: 5 ShuffleBytes-ChangeBit-CMP-PersAutoDict-EraseBytes- DE: "\303\260\343\000\000\000\000\000"-"\377\377\377\377\377\377\377\036"-
#1581477	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 58573 rss: 42Mb L: 96/1600 MS: 3 ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#2097152	pulse  cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 58254 rss: 42Mb
#2151359	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 58144 rss: 42Mb L: 123/1600 MS: 2 CopyPart-EraseBytes-
#2154332	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 58225 rss: 42Mb L: 104/1600 MS: 3 CrossOver-ShuffleBytes-EraseBytes-
#2159855	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 58374 rss: 42Mb L: 100/1600 MS: 3 ChangeBit-EraseBytes-CMP- DE: "#\000\000\000\000\000\000\000"-
#2217851	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 56867 rss: 42Mb L: 99/1600 MS: 1 EraseBytes-
#2235307	REDUCE cov: 187 ft: 593 corp: 98/26Kb lim: 4096 exec/s: 57315 rss: 42Mb L: 97/1600 MS: 1 EraseBytes-
#3230873	NEW    cov: 187 ft: 594 corp: 99/26Kb lim: 4096 exec/s: 56681 rss: 42Mb L: 96/1600 MS: 1 PersAutoDict- DE: "\000\000\000\000\000\000\000\001"-
#4194304	pulse  cov: 187 ft: 594 corp: 99/26Kb lim: 4096 exec/s: 55924 rss: 42Mb
#4582119	REDUCE cov: 187 ft: 594 corp: 99/26Kb lim: 4096 exec/s: 55879 rss: 42Mb L: 1249/1600 MS: 1 CrossOver-
#6632749	DONE   cov: 187 ft: 594 corp: 99/26Kb lim: 4096 exec/s: 54816 rss: 42Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 14820
"\004\000\000\000\000\000\000\000" # Uses: 14860
"\001\000\000\000" # Uses: 14823
"\001\000" # Uses: 14796
"E\003\000\000\000\000\000\000" # Uses: 14852
"\000\000" # Uses: 14863
"\000\000\000\000" # Uses: 14787
" \000\000\000\000\000\000\000" # Uses: 14829
"\000\000\000\377" # Uses: 14840
"H\001\000\000\000\000\000\000" # Uses: 14536
"\001\010" # Uses: 14788
"Q\232u\033\374)\000\000" # Uses: 14711
"\004\000\000\000" # Uses: 14966
"\377\377\377\377\377\377\377\000" # Uses: 15079
"TUUUUUU\005" # Uses: 14717
"\377\377\377\377\377\377\377\011" # Uses: 14669
"\2634Z\036\374)\000\000" # Uses: 14773
"\000\000\000\000\000\000\000\000" # Uses: 14548
"\377\377\377\377\377\377\377\036" # Uses: 14699
"\010\000\000\000\000\000\000\000" # Uses: 14704
"\002\000\000\000\000\000\000\000" # Uses: 14967
"\007\000\000\000" # Uses: 14484
"\017\000\000\000\000\000\000\000" # Uses: 14892
"\377\377\377\377" # Uses: 14758
"\010\000" # Uses: 14949
"\000\000\000\000\000\000\000\004" # Uses: 14705
"\037\000\000\000\000\000\000\000" # Uses: 14610
"\376\377\377\377\377\377\377\007" # Uses: 14663
"Buth" # Uses: 14771
"\000\002\000\000" # Uses: 14558
"\016\000\000\000\000\000\000\000" # Uses: 14589
"\006\000\000\000\000\000\000\000" # Uses: 14294
"\000\000\377\377\377\000\012\253" # Uses: 14547
"\000\000\000\370" # Uses: 14279
"\001\000\000\000\000\000\000\001" # Uses: 14066
"X\000\000\000\000\000\000\000" # Uses: 13901
"\377\377(\374\036Z4\204" # Uses: 13335
"\356\377\377\377" # Uses: 12401
"\377\017" # Uses: 11628
"\000\000\000\000\000\000\000\001" # Uses: 11018
"\303\260\343\000\000\000\000\000" # Uses: 10995
"#\000\000\000\000\000\000\000" # Uses: 9623
###### End of recommended dictionary. ######
Done 6632749 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.SJSAABDR7y corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.yDXRsesEnv corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\027" # Uses: 11738
"\015\000" # Uses: 11872
"\377\377\377\377\377\377\377\010" # Uses: 10845
"\036\000" # Uses: 11605
"\000\000\000\000\000\000\000\002" # Uses: 10926
"\377\377\377\026" # Uses: 11302
"\020\000" # Uses: 11737
"?\017\377\377\377\377\377\377\377\377\000\000\000\000\206\000\000\267\226\013\002\000\377\377\377\377\377\377\377\377\177" # Uses: 8778
"\000\000" # Uses: 11465
"\023\000\000\000\000\000\000\000" # Uses: 10636
"\000\000\000\000\000\000\000\000" # Uses: 10761
"\000\000\000\000\000\000\000\012" # Uses: 10605
"\000\002" # Uses: 11239
"\216\000\000\000\000\000\000\000" # Uses: 10587
"\235\000\000\000" # Uses: 11243
"\377\334" # Uses: 11249
"\377\377\377\005" # Uses: 11241
"\006\000\000\000\000\000\000\000" # Uses: 10610
"\001\002\206,H\000\025\001\002\206,H\000\000\000\000\000\000\000\000\206\201\000\217\001\204\267\000\000\000\000\000\000\000\206\201\000\217\001\204\267\011" # Uses: 8227
"1\0360\034\006\010+\006\001\005\005\007\031\003\015\020" # Uses: 9552
"\377\377\377\377\377\377\000\357" # Uses: 10460
"\262\001\000\000\000\000\000\000" # Uses: 10500
"\300\000\000\000\000\000\000\000" # Uses: 10186
"\220000000?000000000000\201\377\357k\377\377\377\377\377\377\377\377U\377\377\377\377\377\377\377.\377\377\377000000\377\377\377\377\377.\377\377\377\377\357k?\377" # Uses: 7500
"1\202\001J0\202\001F\006\010+\006\001\005\005\007\031\003\015\202\0018\226r\377\357k\377\201\377\377k\377\377\377\377w*\001\377\377\377\3770\377k\377\201\377\377k\377\377\377\377w*\001\377\377\377\3770\377" # Uses: 7555
"\016. \004\000\000\000\225\000\000?\007\000\000" # Uses: 9375
"/\201\377\377k\377\377\377;A\001\010\201\377\377k\377\377\377A\010\201\377\377k\377\377\377A\001\010\201\377\377k\006\000\000\000\000\000\000\000\377\377\377A" # Uses: 7760
"\200\000\000\000" # Uses: 10343
"\377\377\377\221" # Uses: 10048
"\014\371\377\377\177\377\377\377\001\367\204\267" # Uses: 8863
"\007\031\003\0150\226\377\377\377`\377k\377\377\377\377A\001\377\377\377\3771\377\201\377\377$\377\377\377\377k\377\201\377\377k\377\377\377k\377\377\377\377A\001" # Uses: 7242
"\201\244?\017\377\377\377\377\377\377\377\377\000\377\377\377\377\377\377\377\000\000\000\377\377\377\377\377\377\377\377\177\377\377\377\377\377\377\377\377\000\000\000\377\377\377\377\377\377\377U\377\377\377\377\377\377\377\377.\377\377\357k" # Uses: 6852
"\271?\377\377\377\367\222\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000?\017\377\377\377\377\377\377\206\000\000\267\226\013\002\000\377\377\377\377\377\377\377\000\377\377\377\377\377\377\377\000\000" # Uses: 6888
"\377\377\377\377\377\377\377\000" # Uses: 8923
"\001\000\000\000" # Uses: 9380
"]\000\000\000" # Uses: 9417
"\201\377\377k\377\377\377;A\001\010\201\377\377k\377\377\377A\010\201\377\377k\377\375\367~\000\000\224\371\377\000\000\000\000\000\000\377\377\377A\000\000\000\000\377\377\377A\010" # Uses: 6631
"\001\000\000\000\000\000\000\000" # Uses: 8756
"\001\012" # Uses: 8954
"UUUUUUU\001" # Uses: 8490
"\377\002" # Uses: 8829
"\011\000\000\000" # Uses: 8513
"\021\000" # Uses: 8143
"1\020" # Uses: 7909
"\377\377\377\027" # Uses: 7674
"\001\243" # Uses: 7925
"+\006\001\005\005\007\031\003\015A\377\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\377\201\377\377\377k\377\377\377\377\377\377k\377\377\377\377\377k\377\377\377\377" # Uses: 5320
"\201\324\005\325A" # Uses: 7452
"W\002\000\000\000\000\000\000" # Uses: 6925
"\021\000\000\000\000\000\000\000" # Uses: 6941
"+\006\001\005\005\007\031\003\015$\326\200ss\321\032\032\032\032\262\005\267\377\026\033\013\226\226\226\032\032\032\032\032\032\177" # Uses: 5173
"\000\000\001'" # Uses: 6862
"\000\000\000\000\000\011\011H" # Uses: 6235
"1\0240\022\006\010" # Uses: 6446
"\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377\377" # Uses: 4755
"\000\000\000\000\000\000\001\273" # Uses: 6143
"\310\377\377\377" # Uses: 5611
"\017\000\000 " # Uses: 5603
"\274\000\000\000" # Uses: 5458
"1\202\001\0070\202\001\003\006\010+\006\001\005\005\007\031\003\015\201\366\000\204\000\000\000\204?\177\012\000\010\000\006\000\010\377\377\377\005\000\032\032\032\032\032\271\032\032\032\032\032\032\032\032\032\032\032\032\032\032\032\032\032" # Uses: 3810
"\000\000\000\015" # Uses: 5102
"S\000\000\000\000\000\000\000" # Uses: 4637
"\030\000\000\000" # Uses: 4733
"\377\377\377\011" # Uses: 4182
"\177\000" # Uses: 4064
"\001\000\000\000\000\000\005o" # Uses: 3596
"%\000\000\000\000\000\000\000" # Uses: 3619
"\377\177" # Uses: 3778
"\201\377\201\377\377k\367\377\377\377\357k\377\377\201\377\377K" # Uses: 2877
"\001\005\005" # Uses: 3279
"\240\000" # Uses: 3342
"\003\015\023\201\377\357\377\377\377\377\377\375\377k\277\377\377\377\377" # Uses: 2604
"\012\000" # Uses: 2000
"\377\377\377\377\377\377\377\377" # Uses: 1595
"_\201\377\377k\377\377\377;A\001\010\201\377\377k\377\377\377A\010\201\377\377k\377\375\367\000\224\371\377\010\000\000\000\000\000\377\377\377A\000\000\201\377\377k\377\377\377;A\001\010A\010\201\377\377k\377\375\367" # Uses: 966
"0\002\000\000\000\000\000\000" # Uses: 1179
"\377\377\377\377\377\377\377\007" # Uses: 574
"\000\200" # Uses: 417
###### End of recommended dictionary. ######
Done 7447248 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.yDXRsesEnv corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.kYqqveQJL6 corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\000\000\000\001\233" # Uses: 27148
"d=" # Uses: 27192
"U.e" # Uses: 27218
"jp" # Uses: 26892
"U\004\013" # Uses: 27092
"\014\000\000\000\000\000\000\000" # Uses: 27151
"E\004\006" # Uses: 26877
"A\000\000\015" # Uses: 26836
"\340\235\261\344\272\254" # Uses: 26813
"Lo" # Uses: 26961
"U\004\000" # Uses: 26711
"\000\000\000\000\000\000\000\001" # Uses: 26729
"\021\000\000\000\000\000\000\000" # Uses: 26416
"\001\000\000\020" # Uses: 26781
"\020\000\000 " # Uses: 26649
"Q\004\010" # Uses: 26624
"\002\000\000\000\000\000\000\000" # Uses: 26412
"?\000\000\006" # Uses: 26417
"\021\000" # Uses: 26874
"\240\000\000\000\000\000\000\000" # Uses: 26314
"\376\377\377\377" # Uses: 26372
"\021\000\000 " # Uses: 26530
"\216\004\006" # Uses: 26356
"U\004\026" # Uses: 25988
"california" # Uses: 26070
"\001\000\000\000\000\000\001\003" # Uses: 25959
"=s" # Uses: 25868
"\001\000\000\000\000\000\000k" # Uses: 25614
"\024\000\000@" # Uses: 25631
".pe.comoO" # Uses: 25545
"@\000\000\005" # Uses: 25394
"\201\000\000\002" # Uses: 25459
"\377\021" # Uses: 25085
"\001\000\000\000\000\000\001\004" # Uses: 25112
"\377\377\374\320" # Uses: 25358
"u7" # Uses: 25621
"\000\012" # Uses: 25406
"\001\000\000\000\000\000\000\017" # Uses: 25403
"\015\000" # Uses: 24892
"\201\000\000\010" # Uses: 24139
"\012\000\000\000" # Uses: 24442
"U\004R" # Uses: 24283
"\200\001\000\000\000\000\000\000" # Uses: 24157
" \000\000\020" # Uses: 23282
"\"\000\000\000\000\000\000\000" # Uses: 23084
"\000\000\000\011" # Uses: 23251
"\346\235\265\344\272\254" # Uses: 23118
"\017\000\000 " # Uses: 23039
"\000\000\000\000\000\000\0002" # Uses: 22312
"\027\000" # Uses: 22700
"\001\000\000\240" # Uses: 20479
"comp" # Uses: 20371
"\000\000\000\000\000\000\001b" # Uses: 19518
"\017\000\000\000\000\000\000\000" # Uses: 19634
"\001\000\000\000\000\000\000\005" # Uses: 19499
"\000\000\000\375" # Uses: 18371
"\000\000\000\000\000\000\000#" # Uses: 18136
"1:" # Uses: 17071
"\002\235" # Uses: 16888
"pppppp0pp" # Uses: 16819
"\377\017" # Uses: 16588
"\001\000\001\026" # Uses: 16280
"\035\001\000\000\000\000\000\000" # Uses: 15514
"?s" # Uses: 15656
"Uom" # Uses: 11868
"\000\000\000\000" # Uses: 10356
"\032\000" # Uses: 9847
"\026\000\000\000\000\000\000\000" # Uses: 9447
"\375\320" # Uses: 7683
"\003\000\000\000\000\000\000\000" # Uses: 6006
"U\016\006" # Uses: 4337
"=\000\000\000\000\000\000\000" # Uses: 3973
",\004\006" # Uses: 3780
"\001\000\000\025" # Uses: 2702
"A\004\006" # Uses: 1871
"3d" # Uses: 1562
"U/\006" # Uses: 1125
"de" # Uses: 1133
###### End of recommended dictionary. ######
Done 44695874 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.kYqqveQJL6 corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.cfWA6mwEWY corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 122
```
#51821958	NEW    cov: 736 ft: 1849 corp: 684/94Kb lim: 4580 exec/s: 442922 rss: 43Mb L: 186/2079 MS: 1 CopyPart-
#52019462	NEW    cov: 736 ft: 1850 corp: 685/94Kb lim: 4580 exec/s: 440842 rss: 43Mb L: 186/2079 MS: 4 ShuffleBytes-ChangeBit-ShuffleBytes-CopyPart-
#52402834	REDUCE cov: 736 ft: 1850 corp: 685/94Kb lim: 4580 exec/s: 440359 rss: 43Mb L: 145/2079 MS: 2 PersAutoDict-EraseBytes- DE: "z\000\000\000\000\000\000\000"-
#52518827	REDUCE cov: 736 ft: 1850 corp: 685/94Kb lim: 4580 exec/s: 441334 rss: 43Mb L: 31/2079 MS: 3 EraseBytes-ShuffleBytes-ChangeBinInt-
#52989144	REDUCE cov: 736 ft: 1850 corp: 685/94Kb lim: 4580 exec/s: 441576 rss: 43Mb L: 86/2079 MS: 2 PersAutoDict-EraseBytes- DE: "?\000\000\000\000\000\000\000"-
#53038577	REDUCE cov: 736 ft: 1850 corp: 685/94Kb lim: 4580 exec/s: 441988 rss: 43Mb L: 161/2079 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\212\000\000\000\000\000\000\000"-
#53060451	REDUCE cov: 736 ft: 1850 corp: 685/94Kb lim: 4580 exec/s: 442170 rss: 43Mb L: 63/2079 MS: 4 PersAutoDict-ShuffleBytes-EraseBytes-ChangeBinInt- DE: "\000\000\000\000\000\000\000\000"-
#53069734	REDUCE cov: 737 ft: 1851 corp: 686/94Kb lim: 4580 exec/s: 442247 rss: 43Mb L: 135/2079 MS: 3 ChangeBit-ChangeBit-ChangeBinInt-
#53087146	NEW    cov: 737 ft: 1852 corp: 687/94Kb lim: 4580 exec/s: 442392 rss: 43Mb L: 135/2079 MS: 2 ChangeBinInt-CopyPart-
#53091447	NEW    cov: 737 ft: 1853 corp: 688/94Kb lim: 4580 exec/s: 442428 rss: 43Mb L: 135/2079 MS: 1 CopyPart-
#53134632	DONE   cov: 737 ft: 1853 corp: 688/94Kb lim: 4580 exec/s: 439129 rss: 43Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\000" # Uses: 161485
"QNCA" # Uses: 98919
"\266\000\000\000\000\000\000\000" # Uses: 98714
"\376\377\377\377\377\377\377\377" # Uses: 98889
"PNCA" # Uses: 98981
"\003\000\000\000\000\000\000\000" # Uses: 98295
"\363\364\364\364" # Uses: 99228
"0\000\000\000\000\000\000\000" # Uses: 98352
"\256\000c[" # Uses: 98477
"\012\000\000\000\000\000\000\000" # Uses: 97304
"DC\016P" # Uses: 98321
"ONCA" # Uses: 97942
"\001\000\000\000\000\000\000\001" # Uses: 97651
"N\000\000\000\000\000\000\000" # Uses: 97192
"\011\252\252\252\252\252\252\252" # Uses: 96496
"\011\000\000\000\000\000\000\000" # Uses: 96179
"\000\000\000\000\000\000\000:" # Uses: 95776
".\000\000\266" # Uses: 96498
"\012\000\000g" # Uses: 96107
"ACNP" # Uses: 96050
"M\000\000\000\000\000\000\000" # Uses: 95856
"\377\377\377\377\377\377\377\000" # Uses: 95239
"\377\377\377\377\377\377\377\177" # Uses: 95690
"~\000\000\000\000\000\000\000" # Uses: 95314
"\025\000\000\000\000\000\000\000" # Uses: 94747
"\000\000\000\000\000\000\000\230" # Uses: 95210
"]\000\000\000\000\000\000\000" # Uses: 94361
"\365\364\364\363" # Uses: 92970
"\010\000\000\000\000\000\000\000" # Uses: 92639
"\020\001\000\000\000\000\000\000" # Uses: 91232
"3\000\000\000\000\000\000\000" # Uses: 90811
"\321\000\000\000\000\000\000\000" # Uses: 90034
"\326\324\324\325" # Uses: 89785
"DONC" # Uses: 85166
"\255\254\254\254" # Uses: 84006
"\230\000\000\000\000\000\000\000" # Uses: 83922
"\000\000\000\000\000\000\000\010" # Uses: 82022
"\003\252\252\252\252\252\252\253" # Uses: 76339
"\377\377\377\377\377\377\377\377" # Uses: 75238
"\004\000\000\000\000\000\000\000" # Uses: 73644
"\204\000\000\000\000\000\000\000" # Uses: 65850
"p\000\000\000\000\000\000\000" # Uses: 64187
":\001\000\000\000\000\000\000" # Uses: 63219
"z\000\000\000\000\000\000\000" # Uses: 61920
"%CNR" # Uses: 59210
"#\000\000\000\000\000\000\000" # Uses: 53624
"\327ACN" # Uses: 52130
"\235\000\000\000\000\000\000\000" # Uses: 51755
"\001\000\000\000\000\000\000\000" # Uses: 46763
"!\001\000\000\000\000\000\000" # Uses: 44467
"\031\001\000\000\000\000\000\000" # Uses: 44438
"\177\000\000\000\000\000\000\000" # Uses: 35630
"\236:4\236" # Uses: 35237
"\252\254\254\254" # Uses: 33463
"\236\000\000\000\000\000\000\000" # Uses: 25205
"\251\254\254\254" # Uses: 23834
"D\000\000\000\000\000\000\000" # Uses: 23291
"b\000\000\000\000\000\000\000" # Uses: 23392
"\025\000\000\000" # Uses: 22948
"\212\000\000\000\000\000\000\000" # Uses: 22911
"H\000\000\000\000\000\000\000" # Uses: 20904
"\210\000\000\000\000\000\000\000" # Uses: 15982
"\024\000\000\000\000\000\000\000" # Uses: 12086
"h\000\000\000\000\000\000\000" # Uses: 9775
"?\000\000\000\000\000\000\000" # Uses: 9606
"FCNP" # Uses: 7012
###### End of recommended dictionary. ######
Done 53134632 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.cfWA6mwEWY corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.3ljVOEsCN8 corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 121
```
"\001\000\000\000\000\000\000P" # Uses: 4226
"^\000\000\000\000\000\000\000" # Uses: 4269
"%\000\000\000\000\000\000\000" # Uses: 4173
"\200\000\000\000\000\000\000\000" # Uses: 4213
"\"\000\000\000\000\000\000\000" # Uses: 4231
"\000\000\000\000\000\000\000 " # Uses: 4240
"2\000\000\000\000\000\000\000" # Uses: 4155
"\003\000" # Uses: 4191
"\377\377\377\377\377\377\377\034" # Uses: 3966
"8\000\000\000\000\000\000\000" # Uses: 3945
"\000\000\000\000\000\000\000\004" # Uses: 3917
"\001\000\000\000\000\000\000\002" # Uses: 3951
"\377\377\377\377\377\377\377\017" # Uses: 3873
"\377\377\377\377\377\377\377O" # Uses: 3702
"\377\377\377\377\377\377\377?" # Uses: 3806
"\001\000\000\000\000\000\000\200" # Uses: 3741
"\000\000\000\000\000\000\000\035" # Uses: 3766
"!\000\000\000\000\000\000\000" # Uses: 3626
"\000\001\000\000\000\000\000\000" # Uses: 3578
"\001\000\000\000\000\000\020\000" # Uses: 3534
"\001\000\000\000\000\000\000\017" # Uses: 3669
"\001\000\000\000\000\000\0002" # Uses: 3571
"\025\000\000\000\000\000\000\000" # Uses: 3606
"\177\377\377\377\377\377\377\377" # Uses: 3419
"\000\000\000\000\000\000\000\023" # Uses: 3502
"\373\001\000\000\000\000\000\000" # Uses: 3455
"\000\000\000\000\000\000\0002" # Uses: 3388
"\001\000\000\000\000\000\000\333" # Uses: 3177
"\377\037\000\000\000\000\000\000" # Uses: 3280
"Y\000\000\000\000\000\000\000" # Uses: 3291
"\001\000\000\000\000\000\001\220" # Uses: 3206
"\000\000\000\000\000\000\002K" # Uses: 3158
"\377\377\377\377\377\377\377Y" # Uses: 3193
"\004\000" # Uses: 3241
"\377\377\377\377\377\377\377g" # Uses: 3236
"\377\377\377\377\377\377\377\005" # Uses: 3086
"\022\000\000\000\000\000\000\000" # Uses: 2992
"f\000\000\000\000\000\000\000" # Uses: 2952
"\377\000\000\000\000\000\000\000" # Uses: 2983
"\377\377\377\377\377\377\377\026" # Uses: 2935
"\000\000\000\000\000\000\000\025" # Uses: 2865
"\000\000\000\000\000\000\000\012" # Uses: 2854
".\001\000\000\000\000\000\000" # Uses: 2850
"\001\001\000\000\000\000\000\000" # Uses: 2842
"\001\000\000\000\000\000\000\016" # Uses: 2894
"\001\000\000\000\000\000\000\203" # Uses: 2801
"\024\000\000\000\000\000\000\000" # Uses: 2770
"\002\000\000\000" # Uses: 2612
"\376\377\377\377\377\377\377\377" # Uses: 2597
"\377\377\377\377\377\377\3779" # Uses: 2622
"w\001\000\000\000\000\000\000" # Uses: 2493
"\001\000\000\000\000\000\000\005" # Uses: 2527
"\001\000\000\000\000\000\000;" # Uses: 2522
"\000\000\000\000\000\000\003|" # Uses: 2481
",\001\000\000\000\000\000\000" # Uses: 2354
"\037\000\000\000\000\000\000\000" # Uses: 2386
"\001\003" # Uses: 2097
"(\000\000\000\000\000\000\000" # Uses: 2127
"\377\377\377\002" # Uses: 2020
"\000\000\000\003" # Uses: 2005
"\377\377\377\377\377\377\377\002" # Uses: 2004
"\001\000\000\000\000\000\000\032" # Uses: 1828
"\001\000\000\000\000\000\000\011" # Uses: 1737
"\001\000\000\000\000\000\000\025" # Uses: 1615
"\001\000\000\000\000\000\000 " # Uses: 1618
"\000\000\000\000\000\000\000D" # Uses: 1438
"\031\000\000\000\000\000\000\000" # Uses: 1465
"\377\377\377\377\377\377\377\006" # Uses: 1357
"\001\000\000\000\000\000\000x" # Uses: 1328
"\017\000\000\000\000\000\000\000" # Uses: 1094
"7\000\000\000\000\000\000\000" # Uses: 1034
"\377\377\377\377\377\377\377X" # Uses: 694
"\241\000\000\000\000\000\000\000" # Uses: 598
"\000\000\000\000\000\000\0000" # Uses: 436
"\377\377\377\377\377\377\001\000" # Uses: 216
"\276\000\000\000\000\000\000\000" # Uses: 162
"\000\000\000\000\000\000\0009" # Uses: 105
"\000\000\000\000\000\000\000\017" # Uses: 2
###### End of recommended dictionary. ######
Done 9753795 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.3ljVOEsCN8 corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.zkqc7Li1Kx corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\001\224" # Uses: 2883
"\306\306\350{A\375[\022G\311\004@\244\306(3\025\361\036\357" # Uses: 2823
"\000\000\000\000\000\000\000>" # Uses: 2931
";\007\000\000\000\000\000\000" # Uses: 2916
"\001\"" # Uses: 2881
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 7\000\231\201y\005\\\370\2430<\362\330i\352jf\324y\242a\015H\032\371+}Tx)H\240" # Uses: 2790
"\351\377\377\377" # Uses: 2853
"\250\354\222H^\220w\002}\263\012n?\320eG:^\330\006" # Uses: 2779
"U\035\017" # Uses: 2838
"\246:\031\033\211\314\343[\342\377\342\250\212\250\0361\336.eG" # Uses: 2776
"\377\377\377\377\377\3775s" # Uses: 2662
"\005\000\000\000\000\000\000\000" # Uses: 2671
"\000\000\000\000\000\03456" # Uses: 2548
"hnc\277\364\270V\255j9J\373\262-o-\241a\\[" # Uses: 2580
"\001\000\000\200" # Uses: 2645
"\032\002\000\000\000\000\000\000" # Uses: 2576
"\032\002" # Uses: 2539
"\001\000\000\000\000\000\005b" # Uses: 2591
"0\015\365\011*\206H\206\367\015\001\001\013\005\000" # Uses: 2477
"6\007\000\000\000\000\000\000" # Uses: 2356
"\377\027" # Uses: 2406
"\000\000\001\226" # Uses: 2408
"\000\000\000\000\000\000\000!" # Uses: 2349
"A\012\000\000\000\000\000\000" # Uses: 2360
"\034\000\000 " # Uses: 2341
"\377\377\377\373" # Uses: 2344
"\000\000\000\000\000\000\000\010" # Uses: 2318
"\001\000\000\000\000\000\000\214" # Uses: 2275
"\007\000\000\000\000\000\000\000" # Uses: 2285
".\000\000\000\000\000\000\000" # Uses: 2312
"\000\216" # Uses: 2236
"0\015\006\011*\206H\206\367\015\014\001\001\005\000" # Uses: 2233
"\227\001\000\000\000\000\000\000" # Uses: 2176
"\024\000\000\000\000\000\000\000" # Uses: 2155
"8\000\000\000\000\000\000\000" # Uses: 2154
"\000\000\000\000\000\000\002\036" # Uses: 2097
"0!0\011\006\005+\016\003\002\032\005\000\004\024\365g\352\266\372_v1+\352Ln\330\260\313\330C9\"\004" # Uses: 2054
"00\000\000\000\000\000\000" # Uses: 2132
"\305\031)\336\366\227\335\345\177\201 \011B\231b\374\260)4\213" # Uses: 2099
"A\007\000\000\000\000\000\000" # Uses: 2057
"\000\000\000\007" # Uses: 2097
"\001\000\000\000\000\000\002\306" # Uses: 2058
"U\035$" # Uses: 2097
"U\035\021" # Uses: 1996
"\372\016\000\000\000\000\000\000" # Uses: 1964
"\376\001" # Uses: 1882
"\001\000\000\000\000\000\000\022" # Uses: 1925
"\021\000\000 " # Uses: 1803
"\000\000\000\000\000\000\0002" # Uses: 1830
"\006\000" # Uses: 1774
"-\244^\251L\2779\375\205\303\243\203\010\007\322'\365\355\204v" # Uses: 1802
"A\000\000\025" # Uses: 1748
"\000\000\000\000\000\000\002\300" # Uses: 1771
"\013\000" # Uses: 1852
"\001\000\000\000\000\000\000\006" # Uses: 1600
"\001\000\000\002" # Uses: 1574
"\277\002\000\000\000\000\000\000" # Uses: 1566
"\376\377\377\371" # Uses: 1504
"\377\377\001\252" # Uses: 1260
"\377\377\377\377\377\377\377\035" # Uses: 1266
"\000\000\000\001" # Uses: 1192
"\377\377\377\377\377\377\000\226" # Uses: 1145
"\022\000\000\000\000\000\000\000" # Uses: 1035
"\314\001\000\000" # Uses: 1145
"\011p" # Uses: 855
"\001\000\000\000\000\017\007\263" # Uses: 782
"\001\252\252\252\252\252\252\252" # Uses: 760
"\200\377\377\377\377\377\377\370" # Uses: 633
"U\035\034" # Uses: 638
"C\007\000\000\000\000\000\000" # Uses: 562
"\316\001\000\000\000\000\000\000" # Uses: 576
"\334\001\000\000\000\000\000\000" # Uses: 539
"\004\000\000\000\000\000\000\000" # Uses: 277
"\002\000" # Uses: 287
"\377\377\377\377\377\377\377\204" # Uses: 141
"$\252\033\201\357\362'F\322:\347J\351\313\321A\366\324\006#" # Uses: 75
"\012\000\000\240" # Uses: 89
"\020\000\000\000\000\000\000\000" # Uses: 7
###### End of recommended dictionary. ######
Done 9639997 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.zkqc7Li1Kx corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.w9ktwbRbGS corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\012\000\000\000" # Uses: 16502
".\000\000\000\000\000\000\000" # Uses: 16297
"\000\000\000\030" # Uses: 16444
"\001\000\000\000\000\000\001\200" # Uses: 16115
"F\000\000\000\000\000\000\000" # Uses: 16210
"\377\377\377\377\377\377\377Y" # Uses: 15899
"h\006\000\000" # Uses: 16328
"\003\000\000\200" # Uses: 16162
"\211\035\016" # Uses: 16542
"+\006\021" # Uses: 16312
"\006\003U" # Uses: 16266
"U\035\026" # Uses: 16329
"\010\000\000\000" # Uses: 16288
"]\035\037" # Uses: 16412
"\377\377\377\005" # Uses: 16281
"\003\000\000\000" # Uses: 16177
"[\000\000\000\000\000\000\000" # Uses: 16118
"\237\000\000\003" # Uses: 16003
"\377\377\377\377\377\377\377\010" # Uses: 15790
"\000\000\000\000\000\000\000\007" # Uses: 15689
"\000\000\000\004" # Uses: 16085
"\001\000\000\002" # Uses: 16324
"\377\377UL\217*D\343" # Uses: 15636
"\007\000\000\000\000\000\000\000" # Uses: 15866
"\000\000\000\000\000\000\000?" # Uses: 15529
"?\000\000\000\000\000\000\000" # Uses: 15902
"\336\011\000\000\000\000\000\000" # Uses: 15869
"\000\000\000\376" # Uses: 16055
"\377\377\377\377\377\377\377)" # Uses: 15561
"\001\000\000\200" # Uses: 15615
"\376\377\377\377" # Uses: 15694
"\000\000\000\0009\250\374\010" # Uses: 15339
" \000\000\016" # Uses: 15414
"\200\377\377\377\377\377\377\377" # Uses: 15202
"\000\000" # Uses: 15106
"\035\000" # Uses: 15013
"!\000\000\020" # Uses: 15169
"\001\000\000\0009\252d+" # Uses: 14998
"\201\000" # Uses: 14800
"\000\000\000\0009\253z\273" # Uses: 14175
"\000\201" # Uses: 14374
"\006\000\000\000" # Uses: 14378
"\000*" # Uses: 13671
"\377\307" # Uses: 13517
"\002\000\000\240" # Uses: 13493
"*\206H\206\367\015\001\011\017" # Uses: 13056
"U\035\016" # Uses: 13226
"*\206H" # Uses: 12766
":\000\000\000\000\000\000\000" # Uses: 12162
"\026\000\000\000" # Uses: 12376
"-\000\000\000\000\000\000\000" # Uses: 11646
"\014\000\000@" # Uses: 11696
"U\035\036" # Uses: 11399
"U\035\023" # Uses: 11606
"\001\013" # Uses: 11511
"\003\001" # Uses: 11266
"\001\000\000\001" # Uses: 10828
"\177\000\000\010" # Uses: 10858
"\377)" # Uses: 10572
"\013\000\000\000" # Uses: 10462
"\277\000\000\033" # Uses: 9733
")\006\001" # Uses: 9725
"\377\377" # Uses: 7820
"\015\000\000`" # Uses: 6623
"2\000\000\000\000\000\000\000" # Uses: 6190
"\007\000\000\200" # Uses: 5918
"~\377\377\377\377\377\377\377" # Uses: 4163
"\000\000\000\001\001\377" # Uses: 4077
"\005+" # Uses: 3309
"\001\027" # Uses: 3065
"\376\377\377\373" # Uses: 2815
"\231\000" # Uses: 2597
"e\002\000\000" # Uses: 2566
"/\000\000\000\000\000\000\000" # Uses: 2150
"\001\000\000\000\000\000\000\002" # Uses: 2039
"\011\000\000\000\000\000\000\000" # Uses: 1709
"]\035\021" # Uses: 1510
"\377\377\377\3778\251\374\353" # Uses: 1357
###### End of recommended dictionary. ######
Done 24426876 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.w9ktwbRbGS corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.56iB4gzbpX corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
"F\000" # Uses: 19537
"C\000\000\000" # Uses: 19213
"\375\320" # Uses: 19470
"\020\000\000\000\000\000\000\000" # Uses: 19203
"\001\000" # Uses: 19708
"\001\000\000\006" # Uses: 19289
"\377\377\376\376" # Uses: 19208
"\0043333333" # Uses: 19252
"\001\021" # Uses: 19278
"p\000\000\000" # Uses: 19354
"\001\000\000\000\000\000\000\000" # Uses: 19127
"\001\000\000\000" # Uses: 19217
"N\000\000\000" # Uses: 19241
"U\000\000\000" # Uses: 19476
"\270\000\000\000\000\000\000\000" # Uses: 19093
"v\000\000\000" # Uses: 19296
"\000\000\000\006" # Uses: 19314
"\014\000\000\000" # Uses: 19178
"\000\000\000\000\000\000\000\000" # Uses: 19085
"\005\000" # Uses: 19324
"\004\000\000\000\000\000\000\000" # Uses: 19005
"\177\000\000\000\000\000\000\000" # Uses: 19136
"\000\000\000\000\000\000\000\201" # Uses: 19194
"\000\000\000\000\000\000\000\006" # Uses: 18977
"\377A" # Uses: 19071
"\377x" # Uses: 18968
"\320\375" # Uses: 19002
"\001E" # Uses: 19369
"\000\200" # Uses: 19246
"\377\377\377\377\377\377\377\316" # Uses: 19181
"m\000\000\000\000\000\000\000" # Uses: 18858
"\001\000\000\014" # Uses: 19058
"\027\000" # Uses: 19150
"\377\035" # Uses: 19225
"\231\000\000\000\000\000\000\000" # Uses: 18807
"\321\375\000\000" # Uses: 18835
"t\000\000\000\000\000\000\000" # Uses: 18580
"\200\000\000\031" # Uses: 18953
"\301\001\000\000\000\000\000\000" # Uses: 18597
"\253\252\252\252\252\252\252\012" # Uses: 18720
"\377\377\377\377\377\377\377\012" # Uses: 18470
"\000\000\000\000\000\004\343]" # Uses: 18392
"\021\000\000\000" # Uses: 18360
"\000\000\000\000\000\000\000\003" # Uses: 17917
"\321\375" # Uses: 18158
"\377\377\377\377\377\377\377\002" # Uses: 17980
"\002\000\000\000\000\000\000\000" # Uses: 17510
"\000\000\000\000\000\000\000\010" # Uses: 17773
"\377\377\377\377\377\377\377\001" # Uses: 17384
"\377\377" # Uses: 17665
"P\000" # Uses: 17141
"\374\320" # Uses: 17200
"\000\000\000\023" # Uses: 17166
"\001\000\000\000\000\000\000\005" # Uses: 17169
"\001\000\000\024" # Uses: 17037
"\222\000\000\000\000\000\000\000" # Uses: 16856
"\037\001\000\000\000\000\000\000" # Uses: 16137
"\001\000\000k" # Uses: 16071
"\235\000\000\000\000\000\000\000" # Uses: 16053
"\020\000" # Uses: 15911
"\011\000" # Uses: 16068
"\000\000\000#" # Uses: 15784
"\001\000\000\000\000\000\001H" # Uses: 15600
"Y\000\000\000" # Uses: 14930
"\014\000\000\000\000\000\000\000" # Uses: 14665
"w\001\000\000\000\000\000\000" # Uses: 14488
"\230\000" # Uses: 14606
"\001\200" # Uses: 14151
"\377\023" # Uses: 11574
"\033\000\000\000\000\000\000\000" # Uses: 9911
"\000\000\377\376" # Uses: 9784
"\377\377\377\377\377\377\377T" # Uses: 6052
"\012\000\000\300" # Uses: 5374
"+\000\000\000\000\000\000\000" # Uses: 4199
"\000\036" # Uses: 3727
"\377\377\377\377\377\377\377\017" # Uses: 3528
"\377\377\377\377\377\377\377\010" # Uses: 2477
"\377\013" # Uses: 2357
###### End of recommended dictionary. ######
Done 17148590 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.56iB4gzbpX corpus/parse_name`
```

