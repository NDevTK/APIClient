# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 1b7ede08219e3db29fe367a01da55fa803212fc7
run: https://github.com/NDevTK/APIClient/actions/runs/50909229525 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 21
```
  Downloaded clap v4.6.1
  Downloaded num_cpus v1.17.0
  Downloaded bitflags v2.11.1
  Downloaded rustc_version v0.4.1
  Downloaded semver v1.0.28
  Downloaded rustix v1.1.4
  Downloaded thiserror v2.0.18
  Downloaded equivalent v1.0.2
  Downloaded unicode-ident v1.0.24
  Downloaded winnow v1.0.3
  Downloaded utf8parse v0.2.2
  Downloaded current_platform v0.2.0
  Downloaded heck v0.5.0
  Downloaded fastrand v2.4.1
  Downloaded serde_json v1.0.150
  Downloaded libc v0.2.186
  Downloaded memchr v2.8.0
  Downloaded syn v2.0.117
  Downloaded itoa v1.0.18
  Downloaded quote v1.0.45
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
   Compiling rustix v1.1.4
   Compiling colorchoice v1.0.5
   Compiling anstyle v1.0.14
   Compiling rayon-core v1.13.0
   Compiling camino v1.2.2
   Compiling serde_json v1.0.150
   Compiling thiserror v2.0.18
   Compiling serde v1.0.228
   Compiling anstyle-query v1.1.5
   Compiling is_terminal_polyfill v1.70.2
   Compiling getrandom v0.4.2
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling anyhow v1.0.102
   Compiling semver v1.0.28
   Compiling strsim v0.11.1
   Compiling clap_lex v1.1.0
   Compiling current_platform v0.2.0
   Compiling bitflags v2.11.1
   Compiling winnow v1.0.3
   Compiling memchr v2.8.0
   Compiling linux-raw-sys v0.12.1
   Compiling cfg-if v1.0.4
   Compiling itoa v1.0.18
   Compiling heck v0.5.0
   Compiling serde_derive v1.0.228
   Compiling thiserror-impl v2.0.18
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling clap_builder v4.6.0
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling either v1.16.0
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling fastrand v2.4.1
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
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.XcBP3j7674 corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 221
```
"\002\000" # Uses: 209
"\001 " # Uses: 192
"\001\022" # Uses: 177
"\006\000\000\000\000\000\000\000" # Uses: 187
"w\002\000\000\000\000\000\000" # Uses: 167
"\003\000\000\000" # Uses: 191
"\377\377\2579" # Uses: 180
"\356\377\377\377\377\377\377\377" # Uses: 206
"\021\000\000\000\000\000\000\000" # Uses: 205
"\377\377\377\020" # Uses: 171
"\012\000\000\000\000\000\000\000" # Uses: 185
"\360\000\000\000" # Uses: 165
"\000\000\000\030" # Uses: 185
"\377\377\377\377\377\377\3778" # Uses: 153
"\000\000\002\320" # Uses: 162
"\002\000\000\000" # Uses: 159
"=\000\000\000\000\000\000\000" # Uses: 154
"\001\017" # Uses: 152
"\016\006" # Uses: 177
"\003\345" # Uses: 142
"\020\377\377\377\377\377\377\377" # Uses: 146
"y\000\000\000" # Uses: 168
"\022\000" # Uses: 130
"\000\000\000\000\000\000\000\010" # Uses: 126
"\353\000\000\000" # Uses: 167
"\320\307\000\000\000\000\000\000" # Uses: 149
"\001\000\000\000\000\000\377\377" # Uses: 123
"\000\000\000\373" # Uses: 129
"\000\000\000\000\000\000\000/" # Uses: 118
"\001\000\002\320" # Uses: 121
"\000\000\000\000\000\377\377\326" # Uses: 143
"\000\000\000\000\000\000\000\020" # Uses: 126
"\000\017" # Uses: 133
"\320\002\000\000" # Uses: 111
"2\000\000\000\000\000\000\000" # Uses: 109
"\004\000\000\000\000\000\000\000" # Uses: 108
"\001\000\000\022" # Uses: 126
"\337\377\377\377\377\377\377\377" # Uses: 107
"\024\000\000\000" # Uses: 117
"\000\000\000\000\000\000\001\000" # Uses: 107
"\000\010" # Uses: 96
"\340\010\000\000\000\000\000\000" # Uses: 109
"F\000\000\000\000\000\000\000" # Uses: 113
"\000\025" # Uses: 107
"\000\000\000\000\000\000\002\015" # Uses: 108
"\017\000\000\000\000\000\000\000" # Uses: 102
"\005\000" # Uses: 77
"\001\000\000\000\000\000\001\271" # Uses: 78
"\000\000" # Uses: 86
"\001\010\000\000\000\000\000\000" # Uses: 97
"\303\016\000\000\000\000\000\000" # Uses: 85
"\001\000\000\017" # Uses: 88
"\357\004\000\000\000\000\000\000" # Uses: 75
"\377\377\377\016" # Uses: 73
"\230\013" # Uses: 89
"\001\000\000\000\000\000\000\030" # Uses: 74
"\001\000\000\020" # Uses: 65
"e " # Uses: 46
"\377\377\377\003" # Uses: 58
"\377\377\001\312" # Uses: 60
".\000" # Uses: 59
"\010\000" # Uses: 43
"L\000" # Uses: 36
"\000\000\000\000\000\000?\375" # Uses: 32
"\377\377\377\377\377\377\002\017" # Uses: 36
"\007\000\000\000\000\000\000\000" # Uses: 38
"X\377_\000" # Uses: 44
"\361\000\000\000\000\000\000\000" # Uses: 31
"@\000\000\000\000\000\000\000" # Uses: 26
"\001\004" # Uses: 31
"\340\000\000\000" # Uses: 27
"\011\000\000\000\000\000\000\000" # Uses: 38
"\014\000" # Uses: 17
"\376\377\377\377\377\377\377\017" # Uses: 27
"\376\377\377\377\377\377\377\365" # Uses: 8
"\376\377\377\377\377\377\377\037" # Uses: 6
"\260\000\000\000" # Uses: 7
"\001@" # Uses: 0
###### End of recommended dictionary. ######
Done 286896 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.XcBP3j7674 corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.BgIDs0ZpXi corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 122
```
"\000\000\000\011" # Uses: 1916
"U\035\012" # Uses: 1842
"\010\000\000\340" # Uses: 1975
"\001\000\000\200" # Uses: 1892
"\377\377\377\377\377\377\377\005" # Uses: 1890
"\001\000\000\000\000\000'\020" # Uses: 1861
"0\015\006\206\015\206*H\367\011\001\001\013\005\000" # Uses: 1874
"\377\004" # Uses: 1759
"\377\377\377\377\377\377\377\000" # Uses: 1864
"\024\000\000\000" # Uses: 1823
"\013\000\000 " # Uses: 1759
"U\035\027" # Uses: 1854
"U\025#" # Uses: 1932
"\017\000" # Uses: 1850
"\005\000\000\000\000\000\000\000" # Uses: 1735
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \370\315c\274\003J\001W\331x\272\225\2215\014\324\363\231\250\332\206=~\034\177\010\233\330Y\336\314Y" # Uses: 1771
"\005\000\000\000" # Uses: 1685
"\000\006" # Uses: 1771
"\001\000\000\000" # Uses: 1725
"\000\000\000\000\000\000\000\006" # Uses: 1702
"\267\003\000\000\000\000\000\000" # Uses: 1735
"\376\377\377\377" # Uses: 1731
"\016\000" # Uses: 1680
"\020\000" # Uses: 1703
"\035\200\013\025" # Uses: 1686
"1\0250\023\006\003U\004\003\014\014interm" # Uses: 1601
"\372\377\377\377" # Uses: 1589
"\000\000\000\000\000\000\000\001" # Uses: 1630
"\006\000" # Uses: 1607
"i\002\000\000\000\000\000\000" # Uses: 1544
"\004\000" # Uses: 1496
"\000\000\000\000\000\000\007\345" # Uses: 1419
"\024\000\000\000\000\000\000\000" # Uses: 1487
"\377\377\377\326" # Uses: 1503
"\377\377\377\377\377\377\377\012" # Uses: 1480
"\001\000\000\000\000\000\003\236" # Uses: 1543
"\000\000\000\014" # Uses: 1398
"@\000\000\010" # Uses: 1439
"\377\377\0100" # Uses: 1453
"\377\024" # Uses: 1357
"\001\000\000\000\000\000\007\345" # Uses: 1391
"\000\000\000\000\000\000\001\024" # Uses: 1230
"\000\000\000\200" # Uses: 1264
"\001\000\000\005" # Uses: 1237
"\000\000\000\000\000\000\000\020" # Uses: 1224
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 S\363n\270Ly\240T\255\320\037\271\340E,xe\337\322%;\215\025m\201i\344\003>\333\252\373" # Uses: 1259
"0\015\006\011*\206H\206\367\015\001\001\013\005\020" # Uses: 1213
"\377\377\377\377" # Uses: 1123
"\201\000\000\000" # Uses: 1110
"\377\377\377\377\377\377\006o" # Uses: 1194
"\000\000\000\000\000\000\000\004" # Uses: 1113
"\000\000\000\006" # Uses: 1039
"\001\000\000\000\000\000\000\011" # Uses: 1019
"\013\000\000\000\000\000\000\000" # Uses: 984
"U\035\017" # Uses: 1011
"\000\000\000\023" # Uses: 982
"\012\000\000 " # Uses: 971
"\015\000\000\000" # Uses: 929
"\031\000\000\000" # Uses: 904
"\200\000\000\000" # Uses: 950
"\000\000\000\000\000\000\000\014" # Uses: 784
"\023\000\000\000" # Uses: 758
"0\015\377\377\377\377\377\377\377\377\001\001\013\005\000" # Uses: 676
"\373\377\377\377" # Uses: 532
"\377\022" # Uses: 547
"\375\377\377\377" # Uses: 502
"\013\000\000\000" # Uses: 495
"\002\000" # Uses: 435
"\005\000" # Uses: 428
"\377\377\377\377\377\377\002\270" # Uses: 420
"\000\000\000\000\000\000\003\230" # Uses: 383
"\377\177" # Uses: 346
"U\035\354" # Uses: 279
"\001\000\000\000\000\000\000\354" # Uses: 228
"\021\000\000\000" # Uses: 23
"\001\000\000\000\000\000\000\036" # Uses: 5
"\003\000\000\000" # Uses: 5
"\374\377\377\377" # Uses: 1
###### End of recommended dictionary. ######
Done 3230318 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.BgIDs0ZpXi corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.uYPZjnc3Zw corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
#38730781	REDUCE cov: 452 ft: 863 corp: 230/7715b lim: 4096 exec/s: 472326 rss: 42Mb L: 35/133 MS: 4 ChangeBit-ChangeBinInt-InsertByte-EraseBytes-
#40037986	REDUCE cov: 452 ft: 863 corp: 230/7713b lim: 4096 exec/s: 471035 rss: 42Mb L: 53/133 MS: 5 ShuffleBytes-CopyPart-EraseBytes-PersAutoDict-ChangeBinInt- DE: "\377\377"-
#44379694	REDUCE cov: 452 ft: 863 corp: 230/7712b lim: 4096 exec/s: 467154 rss: 42Mb L: 4/133 MS: 3 EraseBytes-CopyPart-ChangeBit-
#48063003	REDUCE cov: 452 ft: 863 corp: 230/7711b lim: 4096 exec/s: 466631 rss: 42Mb L: 4/133 MS: 4 CMP-EraseBytes-ShuffleBytes-CopyPart- DE: "\002\004"-
#48185489	NEW    cov: 452 ft: 864 corp: 231/7756b lim: 4096 exec/s: 467820 rss: 42Mb L: 45/133 MS: 1 CopyPart-
#48655172	REDUCE cov: 452 ft: 864 corp: 231/7747b lim: 4096 exec/s: 467838 rss: 42Mb L: 14/133 MS: 3 EraseBytes-CMP-ChangeByte- DE: "0\014"-
#52010469	REDUCE cov: 452 ft: 864 corp: 231/7746b lim: 4096 exec/s: 468562 rss: 42Mb L: 5/133 MS: 2 EraseBytes-CopyPart-
#52300597	REDUCE cov: 452 ft: 864 corp: 231/7745b lim: 4096 exec/s: 466969 rss: 42Mb L: 10/133 MS: 3 EraseBytes-ShuffleBytes-ChangeBinInt-
#52408303	REDUCE cov: 452 ft: 864 corp: 231/7744b lim: 4096 exec/s: 467931 rss: 42Mb L: 9/133 MS: 1 EraseBytes-
#52481900	REDUCE cov: 452 ft: 864 corp: 231/7743b lim: 4096 exec/s: 468588 rss: 42Mb L: 4/133 MS: 2 ChangeByte-EraseBytes-
#52752717	REDUCE cov: 452 ft: 864 corp: 231/7739b lim: 4096 exec/s: 466838 rss: 42Mb L: 4/133 MS: 2 EraseBytes-ChangeBit-
#52792493	REDUCE cov: 452 ft: 864 corp: 231/7738b lim: 4096 exec/s: 467190 rss: 42Mb L: 8/133 MS: 1 EraseBytes-
#53564759	REDUCE cov: 452 ft: 864 corp: 231/7737b lim: 4096 exec/s: 469866 rss: 42Mb L: 7/133 MS: 1 EraseBytes-
#53980997	REDUCE cov: 452 ft: 864 corp: 231/7736b lim: 4096 exec/s: 469399 rss: 42Mb L: 6/133 MS: 3 ShuffleBytes-CopyPart-EraseBytes-
#56427862	DONE   cov: 452 ft: 864 corp: 231/7736b lim: 4096 exec/s: 466345 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 85876
"\377\377" # Uses: 86152
"\006\000\000\000\000\000\000\000" # Uses: 81523
"\377\377\377\377\377\377\377\377" # Uses: 80664
"\201\000\000\001" # Uses: 85120
"\000\000\000\021" # Uses: 84857
"j\004" # Uses: 85754
"\001\200" # Uses: 85581
"\377\377\377\377\377\377\377Q" # Uses: 80987
"\212\377\037\340" # Uses: 85217
"\300\037\377\203" # Uses: 85392
"\252?\000\300" # Uses: 85447
"\035\000\000@" # Uses: 85552
"*\004" # Uses: 86013
"\340\003" # Uses: 85652
"\001\000\000\000\000\000\000\027" # Uses: 81114
"*\001" # Uses: 85370
"8\000\000\000\000\000\000\000" # Uses: 81398
"\004\000\000\000\000\000\000\000" # Uses: 81490
"\012\000\000 " # Uses: 84809
"\001\000" # Uses: 85817
"\200\000\000\000" # Uses: 84656
"\377\377\377\377\377\377\377^" # Uses: 81078
"\000\000\000\000\000\000\000\000" # Uses: 80681
"\377\011" # Uses: 86191
"*\003" # Uses: 85789
"2\222" # Uses: 85646
"\000\000" # Uses: 86171
"\000\000\000\000\000\000\000\015" # Uses: 80909
"\376\377\377\377\377\377\377\377" # Uses: 80683
"\000\000\000\000\000\000\000\001" # Uses: 81250
"\200\000\000\016" # Uses: 84847
"\013\000\000 " # Uses: 85324
"\012\000\000\000" # Uses: 85268
"\020\000\000 " # Uses: 85305
"\177\000\000\001" # Uses: 84855
"\002\000\000\000" # Uses: 84294
"\034\000\000@" # Uses: 84813
"\377\377\377\377\377\377\377\024" # Uses: 81196
"\"\003" # Uses: 85434
"\001\000\000\000\000\0008\322" # Uses: 81639
"oc.\000" # Uses: 84894
"\327\003" # Uses: 85509
"\001\000\000\000\000\000\000n" # Uses: 80159
" \000\000\015" # Uses: 84596
"\004\003" # Uses: 84812
"\0031" # Uses: 85112
"g\004" # Uses: 84714
"[\004" # Uses: 84409
"\025\000\000\000\000\000\000\000" # Uses: 80170
"'\004" # Uses: 84107
"\334\000\000\000\000\000\000\000" # Uses: 77958
"\001\000\000\000\000\000\000\000" # Uses: 75544
"\000\000\000\000\000\000\000\014" # Uses: 72077
"\377\2020-" # Uses: 67600
"\000\000\000\006" # Uses: 61665
"\377\377\377\003" # Uses: 60624
"*\002" # Uses: 49102
"\377\377\377\377\377\377\377\271" # Uses: 38020
"\001\000\000\000\000\000\000)" # Uses: 36552
"0\014" # Uses: 29826
"\002\004" # Uses: 11628
###### End of recommended dictionary. ######
Done 56427862 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.uYPZjnc3Zw corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.ZRqWThD3HE corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\000\000\000\373" # Uses: 4756
"\000\000\000\000\000\000\004[" # Uses: 4653
"\001\000\000\020" # Uses: 4744
"U\035%" # Uses: 4709
"http://example\001\000\000\000\000\000\000\000.crl" # Uses: 4775
"\002\003\000\000\000\000\000\000" # Uses: 4792
"\007\000\000\000\000\000\000\000" # Uses: 4949
"\377\377\377\001" # Uses: 4712
"\377\377" # Uses: 4786
"/\000\000\000\000\000\000\000" # Uses: 4786
"\000\200" # Uses: 4720
"+\006\001" # Uses: 4696
"U\035\023" # Uses: 4703
"\200\000" # Uses: 4650
"1\0350\033\006\003U\004\003\014\024test intcrmediate ca" # Uses: 4612
"\357\377\377\377" # Uses: 4743
"\275\001" # Uses: 4649
"\360\001\000\000\000\000\000\000" # Uses: 4623
"*\000\000\000\000\000\000\000" # Uses: 4553
"\325\377\377\377" # Uses: 4621
"\377\377\377\377\377\377\377\037" # Uses: 4651
"\020\000\000 " # Uses: 4575
"\377\377\377\326" # Uses: 4587
"http://e:ample.com/foo.crl" # Uses: 4596
"\000\000\000\000\000\000\000\001" # Uses: 4532
"\377\377\377\017" # Uses: 4536
"1\0350\033\006\003U\004\003\014\024test intermediate+ca" # Uses: 4557
"\202\000\000\000\000\000\000\000" # Uses: 4395
"\000\000\000\000\000\000\000\033" # Uses: 4644
"\004\000\000\000" # Uses: 4413
"\336\377\377\377" # Uses: 4516
"U\035\340" # Uses: 4421
"\000\000\000\000\000\000\000," # Uses: 4507
"\000\000\000\365" # Uses: 4350
"\377\334g\310\246\015\326|" # Uses: 4415
"\200\000\000\006" # Uses: 4390
"\000\027" # Uses: 4214
"\000\000\000\363" # Uses: 4212
"U\035\021" # Uses: 4187
"\001\000\000\000\000\000\012)" # Uses: 4141
"\001\000\000\000\000\000\000\223" # Uses: 4136
"\377\177" # Uses: 4150
"\377\377\377\377\377\377\377\017" # Uses: 4197
"\377\377\377\364" # Uses: 4206
"J\001\000\000\000\000\000\000" # Uses: 4163
"\315\001" # Uses: 4142
"U\035\033" # Uses: 4079
"\377\377\377\377\377\377\377#" # Uses: 3953
"\001\000" # Uses: 3989
"\377\005" # Uses: 3943
"\177\000\000\022" # Uses: 4047
"\015\000" # Uses: 3866
"\006\000\000\000" # Uses: 3957
"\012\000\000\200" # Uses: 3928
"\000\000\000\000\000\000\000\010" # Uses: 3785
"\016\000\000\000" # Uses: 3731
"?\001\000\000\000\000\000\000" # Uses: 3741
"\017\000\000 " # Uses: 3691
"\000\000\000\000\000\000\000\002" # Uses: 3614
"\021\000\000\000\000\000\000\000" # Uses: 3645
"\011\000\000\000\000\000\000\000" # Uses: 3550
",\000\000\000\000\000\000\000" # Uses: 3603
"\000\000\000\000\000\000\002\254" # Uses: 3477
"\200\000\000\000" # Uses: 3116
"\377\377\377\377\377\377\377\000" # Uses: 3211
"\024\000\000\000\000\000\000\000" # Uses: 2961
"S\304\356\244\331{\252\346" # Uses: 3073
"\375\377\377\377" # Uses: 2803
"\034\000\000\240" # Uses: 2671
"\026\000\000@" # Uses: 2417
"1\0350\033\006\003U\004\003\014\024test intereediate ca" # Uses: 2329
"U\212\023" # Uses: 1795
"\000\000\000\000\000\000\001\330" # Uses: 1774
"\001\000\000\000\000\000\000\014" # Uses: 1569
"\000\000\000\000\000\000\000\351" # Uses: 1243
"\177\000" # Uses: 1078
"_\000\000\000\000\000\000\000" # Uses: 993
"\010\000\000\200" # Uses: 788
###### End of recommended dictionary. ######
Done 7760480 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.ZRqWThD3HE corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.u7LVRMeJLL corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"\312\314\314\014" # Uses: 5882
"%\000\000\000\000\000\000\000" # Uses: 5785
"\014C\352\213\315\351\374;\312\026Vd\254\202\025V~4\211\3259:\014\201\341\247\221A\231.\031S" # Uses: 5793
",\231\216v\021`\303\260m\202\372\251\375\307T]\233\332\236\266\003\020\371\222\252Q\012b\200\267BE" # Uses: 5792
"\001\000\000\000\000\000\000\342" # Uses: 5719
"\001\000\000\000\000\000\000\024" # Uses: 5704
"\024\000\000\000" # Uses: 5737
"\004\335\351\252\232y\366\024\230h#%\372\010p'g\007\373\234\251S\204\022\013F\2112hIO\311" # Uses: 5561
"Blocked" # Uses: 5733
"Y\000\000\000\000\000\000\000" # Uses: 5510
"BlockelSPKIs" # Uses: 5620
"\377\002" # Uses: 5522
"\377\012" # Uses: 5505
"\366\377\377\377" # Uses: 5419
"VPKMs" # Uses: 5398
"\377\377\377\377\377\377\377V" # Uses: 5421
"\376\377\377\377" # Uses: 5404
"m\000\000\000" # Uses: 5331
"Limit" # Uses: 5234
"\000\004" # Uses: 5160
"n\000\000\000" # Uses: 5101
"\013\000\000\000\000\000\000\000" # Uses: 5113
"\011\000\000\000" # Uses: 4820
"\010\000\000\000" # Uses: 4807
"\314\314\314\014" # Uses: 4871
"\244\351\257\001An:\002\233]5\345\261\031\336\000\317\341V\305\317\225\374\202<\366\320^<\032\2027" # Uses: 4932
"LiLiHm" # Uses: 4812
"{\000\000\000\000\000\000\000" # Uses: 4699
"\377\377\377\002" # Uses: 4840
"\000\000\000\367" # Uses: 4719
"\000\000\000\017" # Uses: 4736
"\000\000\000\376" # Uses: 4746
"\347\002\000\000\000\000\000\000" # Uses: 4695
"Veersion" # Uses: 4565
"\020\000\000\000" # Uses: 4575
"\377\377\377\015" # Uses: 4516
"o\000\000\000" # Uses: 4441
"\014\000\000\000" # Uses: 4490
".eque" # Uses: 4285
"SubtentType" # Uses: 4351
"\000\000\000\024" # Uses: 4137
"\001\000\000\000\000\000\000\002" # Uses: 4177
"\377\377\377\377\377\377\377+" # Uses: 4177
"\001\000\000\000\000\000\000\001" # Uses: 3931
"\020\000\000\000\000\000\000\000" # Uses: 3944
"Q\014\000\000\000\000\000\000" # Uses: 3910
"\377\022" # Uses: 3811
"\325\377\377\377" # Uses: 3628
"k\000\000\000\000\000\000\000" # Uses: 3686
"\012\000\000\000" # Uses: 3646
"\001\000\000\000\000\000\001\230" # Uses: 3516
"\000\000\000\360" # Uses: 3472
"\377\377\377\377\377\377\3777" # Uses: 3494
"\377\377\377\025" # Uses: 3394
"l\000\000\000\000\000\000\000" # Uses: 3257
"\000\000\000\000\000\000\000L" # Uses: 3257
"\001\000\000\000\000\000\000\005" # Uses: 3312
"\000\000\000\012" # Uses: 3138
"\377\377\377\363" # Uses: 3062
"\000\000*(\273\374wp" # Uses: 3139
"\210\000\000\000" # Uses: 3015
"(\000\000\000" # Uses: 3012
"\031\000" # Uses: 2902
"\001\000\000\005" # Uses: 2642
"\376\377\377\372" # Uses: 2689
"\001\000\000\000\000\000\000\016" # Uses: 2682
"\377\377\377\033" # Uses: 2607
"K\270\363[\241\341&\370\335\341\260\304 b^\330m\316a\247\275\332\333\336\251\253\245x\377\023\024^" # Uses: 2682
"~\000\000\000\000\000\000\000" # Uses: 2378
"ContentT" # Uses: 2112
"\000\000\000\007" # Uses: 1963
"\001\002" # Uses: 1786
"Block+umP\015" # Uses: 1631
"P\000\000\000\000\000\000\000" # Uses: 1451
"O\000\000\000\000\000\000\000" # Uses: 1333
"C*ntentT" # Uses: 964
"6\352\226\022\214\211\203\237\266!\370\255\016\036\340\271\302 ob\253{M\242\306vX\223\311\267\316\322" # Uses: 767
"\007\000\000\000" # Uses: 745
###### End of recommended dictionary. ######
Done 14769339 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.u7LVRMeJLL corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.BK4mR9GOOU corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\006\036" # Uses: 3171
"\377\377\377\377\377\377\377>" # Uses: 3185
"1\000\000\000\000\000\000\000" # Uses: 3089
"\032\000\000@" # Uses: 3261
"\275\275" # Uses: 3185
"\001\200" # Uses: 3071
"7\000\000\000\000\000\000\000" # Uses: 3061
"\004\004\000\000" # Uses: 3076
"$1" # Uses: 3077
"\001\000\000\000\000\000\000=" # Uses: 2953
"\000\000\000\000\000\000\000\010" # Uses: 2925
"\377\37704" # Uses: 3070
"\205\000\000\000\000\000\000\000" # Uses: 2859
"\002\000\000\000\000\000\000\000" # Uses: 2891
"r\000\000\000\000\000\000\000" # Uses: 2838
"\377\377" # Uses: 2978
"\011\000\000\000\000\000\000\000" # Uses: 2971
"\014\000\000\000\000\000\000\000" # Uses: 2980
"8\000\000\000\000\000\000\000" # Uses: 2970
"\033\000\000\200" # Uses: 2894
"\001\000\000\000\000\000\0008" # Uses: 2813
"\376\320" # Uses: 2787
"\000\000\000\000\000\000\000n" # Uses: 2719
"\0060\000\000" # Uses: 2793
"\001\0000\010" # Uses: 2804
"\377\377\376\376" # Uses: 2818
"\000\000\377\376" # Uses: 2822
"\007\000\000\000" # Uses: 2690
"#+" # Uses: 2703
"\015\000\000\000" # Uses: 2654
"\004\004\004\004" # Uses: 2674
"!\000\000\000\000\000\000\000" # Uses: 2645
"\376\377" # Uses: 2598
"\177\000\000\000" # Uses: 2514
"\000\000\012\005" # Uses: 2407
"\001\000\000\000" # Uses: 2540
"\010\000\000\000\000\000\000\000" # Uses: 2528
"11\000\000" # Uses: 2443
"\001\000\375\320" # Uses: 2320
"\001\000\000\000\000\000\000%" # Uses: 2309
"\001\000\000\000\000\000\000\003" # Uses: 2296
"#&" # Uses: 2251
"\0371\000\300" # Uses: 2177
"*\000\000\000\000\000\000\000" # Uses: 2071
"\015\027\000\000" # Uses: 2178
"\020\000\000\000\000\000\000\000" # Uses: 2005
"\011\012" # Uses: 2098
"\000\000\000\000\000\000\000\"" # Uses: 2069
"\000\000\000\000\000\000\000\020" # Uses: 1978
"\001\000\000\000\000\000\000K" # Uses: 1937
"\377\377\377\377\377\377\377\023" # Uses: 1935
"\000\003" # Uses: 1893
"\320\375" # Uses: 1833
"\177\000" # Uses: 1799
"\377\377\377&" # Uses: 1836
"\000\000\000\000\000\000\000 " # Uses: 1823
"\361\375" # Uses: 1770
"\377\377\003\326" # Uses: 1718
"\000\000\000\024" # Uses: 1669
"\001\000\000\000\000\000\000\011" # Uses: 1597
"\021\000" # Uses: 1374
"\000\000\000\000\000\000\000\030" # Uses: 1424
"`\000\000\000\000\000\000\000" # Uses: 1224
"\321\375" # Uses: 1260
"\377\377\377\377" # Uses: 1129
"Q<\002\000\000\000\000\000" # Uses: 1019
"\377\377\377\177" # Uses: 855
"\003\003" # Uses: 911
"\001\000\000\000\000\000\000\001" # Uses: 798
"\001\005" # Uses: 635
"\377\377/0" # Uses: 465
"\377\377\374\320" # Uses: 501
"\377\035\012\004" # Uses: 352
"\001\000\000\000\000\000\000/" # Uses: 359
"\001\034" # Uses: 224
"[\021\000\000" # Uses: 99
"\000\000\000\000\000\000\000\012" # Uses: 58
"\021\000\000\000\000\000\000\000" # Uses: 39
###### End of recommended dictionary. ######
Done 4402288 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.BK4mR9GOOU corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.YxEsiUbsao corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 104
```
#1990645	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19709 rss: 42Mb L: 23/693 MS: 3 CopyPart-ChangeByte-EraseBytes-
#1990915	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19712 rss: 42Mb L: 120/693 MS: 5 ChangeASCIIInt-ChangeASCIIInt-ChangeASCIIInt-CMP-EraseBytes- DE: "\014\000"-
#1990926	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19712 rss: 42Mb L: 129/693 MS: 1 EraseBytes-
#1991022	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19713 rss: 42Mb L: 69/693 MS: 1 EraseBytes-
#1991296	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19715 rss: 42Mb L: 78/693 MS: 4 PersAutoDict-InsertByte-ChangeBinInt-EraseBytes- DE: "\001\000\000H"-
#1991422	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19717 rss: 42Mb L: 122/693 MS: 1 EraseBytes-
#1991671	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19719 rss: 42Mb L: 24/693 MS: 4 ShuffleBytes-ChangeASCIIInt-CrossOver-EraseBytes-
#1991722	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19720 rss: 42Mb L: 64/693 MS: 1 EraseBytes-
#1992206	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19724 rss: 42Mb L: 133/693 MS: 4 InsertByte-CopyPart-CrossOver-EraseBytes-
#1992312	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19725 rss: 42Mb L: 48/693 MS: 1 EraseBytes-
#1992320	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19725 rss: 42Mb L: 98/693 MS: 3 ShuffleBytes-ChangeASCIIInt-EraseBytes-
#1992891	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19731 rss: 42Mb L: 25/693 MS: 1 EraseBytes-
#1993354	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19736 rss: 42Mb L: 639/693 MS: 3 ShuffleBytes-EraseBytes-CopyPart-
#1993850	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19547 rss: 42Mb L: 316/693 MS: 1 EraseBytes-
#1993887	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19547 rss: 42Mb L: 191/693 MS: 2 CMP-EraseBytes- DE: "\000\000\000\000\000\000\000\002"-
#1993914	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19548 rss: 42Mb L: 50/693 MS: 2 ChangeBinInt-EraseBytes-
#1994220	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19551 rss: 42Mb L: 26/693 MS: 1 EraseBytes-
#1994456	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19553 rss: 42Mb L: 622/693 MS: 1 EraseBytes-
#1994477	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19553 rss: 42Mb L: 107/693 MS: 1 EraseBytes-
#1995032	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19559 rss: 42Mb L: 494/693 MS: 5 ChangeByte-EraseBytes-ChangeBinInt-ChangeByte-CopyPart-
#1995851	REDUCE cov: 2128 ft: 13864 corp: 3367/431Kb lim: 702 exec/s: 19567 rss: 42Mb L: 105/693 MS: 4 ChangeBit-ShuffleBytes-ChangeBit-EraseBytes-
#1995932	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19567 rss: 42Mb L: 555/693 MS: 1 CopyPart-
#1996084	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19569 rss: 42Mb L: 73/693 MS: 2 ChangeByte-EraseBytes-
#1996221	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19570 rss: 42Mb L: 573/693 MS: 2 ChangeBit-EraseBytes-
#1996336	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19571 rss: 42Mb L: 63/693 MS: 5 ChangeBinInt-InsertByte-CopyPart-ShuffleBytes-EraseBytes-
#1996493	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19573 rss: 42Mb L: 283/693 MS: 2 ChangeBit-EraseBytes-
#1996595	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19574 rss: 42Mb L: 79/693 MS: 2 ShuffleBytes-EraseBytes-
#1996954	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19577 rss: 42Mb L: 324/693 MS: 4 ChangeASCIIInt-PersAutoDict-ChangeByte-EraseBytes- DE: ".0.0.1\240"-
#1997535	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19583 rss: 42Mb L: 69/693 MS: 1 EraseBytes-
#1997551	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19583 rss: 42Mb L: 5/693 MS: 1 EraseBytes-
#1997842	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19586 rss: 42Mb L: 202/693 MS: 1 EraseBytes-
#1998034	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19588 rss: 42Mb L: 118/693 MS: 2 InsertByte-EraseBytes-
#1998120	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19589 rss: 42Mb L: 115/693 MS: 1 EraseBytes-
#1998591	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19594 rss: 42Mb L: 35/693 MS: 1 EraseBytes-
#1998630	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19594 rss: 42Mb L: 182/693 MS: 4 InsertByte-ChangeASCIIInt-CMP-EraseBytes- DE: "\003\000\000\000"-
#1998718	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19595 rss: 42Mb L: 348/693 MS: 3 CopyPart-InsertRepeatedBytes-EraseBytes-
#1998874	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19596 rss: 42Mb L: 174/693 MS: 1 EraseBytes-
#1999200	REDUCE cov: 2128 ft: 13865 corp: 3368/431Kb lim: 702 exec/s: 19600 rss: 42Mb L: 56/693 MS: 1 EraseBytes-
#1999257	NEW    cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19600 rss: 42Mb L: 404/693 MS: 2 PersAutoDict-ChangeASCIIInt- DE: "51"-
#1999546	REDUCE cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19603 rss: 42Mb L: 97/693 MS: 4 ShuffleBytes-PersAutoDict-InsertByte-EraseBytes- DE: "?W"-
#1999592	REDUCE cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19603 rss: 42Mb L: 67/693 MS: 1 EraseBytes-
#1999688	REDUCE cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19604 rss: 42Mb L: 36/693 MS: 1 EraseBytes-
#1999694	REDUCE cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19604 rss: 42Mb L: 15/693 MS: 1 EraseBytes-
#1999805	REDUCE cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19605 rss: 42Mb L: 10/693 MS: 1 EraseBytes-
#1999866	REDUCE cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19606 rss: 42Mb L: 241/693 MS: 1 EraseBytes-
#1999902	REDUCE cov: 2128 ft: 13869 corp: 3369/431Kb lim: 702 exec/s: 19606 rss: 42Mb L: 26/693 MS: 1 EraseBytes-
#2000508	NEW    cov: 2128 ft: 13870 corp: 3370/432Kb lim: 702 exec/s: 19612 rss: 42Mb L: 622/693 MS: 1 ShuffleBytes-
#2000646	REDUCE cov: 2128 ft: 13870 corp: 3370/432Kb lim: 702 exec/s: 19614 rss: 42Mb L: 253/693 MS: 3 ChangeByte-ChangeByte-EraseBytes-

thread '<unnamed>' (5366) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5366== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 1 CrossOver-; base unit: b4b060751936593a270b19c68b092e3d420b8b09
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-cdaa153ba0e8695dc7c486bc360dccc111a2638f

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-cdaa153ba0e8695dc7c486bc360dccc111a2638f

Output of `std::fmt::Debug`:

	[49, 50, 48, 32, 46, 52, 42, 44, 73, 48, 73, 65, 73, 45, 73, 102, 195, 179, 195, 179, 49, 102, 46, 120, 110, 45, 45, 97, 97, 97, 97, 74, 74, 74, 74, 74, 74, 74, 97, 97, 97, 97, 97, 97, 97, 74, 74, 74, 74, 74, 74, 74, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 49, 57, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 48, 48, 102, 46, 120, 110, 45, 45, 53, 48, 45, 202, 183, 81, 81, 83, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 97, 109, 112, 108, 101, 44, 98, 63, 10, 49, 44, 50, 33, 2, 2, 46, 2, 46, 2, 42, 48, 48, 48, 102, 46, 120, 49, 50, 48, 44, 48, 46, 52, 32, 73, 73, 73, 73, 45, 73, 102, 195, 179, 195, 179, 48, 102, 46, 120, 110, 45, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 92, 0, 50, 53, 54, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 54, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 0, 0, 0, 0, 0, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42, 42, 42, 0, 0, 16, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 90, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 42, 42, 42, 42, 42, 42, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 54, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 0, 0, 0, 0, 0, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 54, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 0, 0, 0, 0, 0, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42, 42, 42, 0, 110, 45, 97, 97, 46, 48, 102, 46, 120, 0, 16, 14, 0, 0, 0]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-cdaa153ba0e8695dc7c486bc360dccc111a2638f

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-cdaa153ba0e8695dc7c486bc360dccc111a2638f

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.YxEsiUbsao corpus/dns_hosts_parse`
```
reasons:
```
16848-#2000508	NEW    cov: 2128 ft: 13870 corp: 3370/432Kb lim: 702 exec/s: 19612 rss: 42Mb L: 622/693 MS: 1 ShuffleBytes-
16849-#2000646	REDUCE cov: 2128 ft: 13870 corp: 3370/432Kb lim: 702 exec/s: 19614 rss: 42Mb L: 253/693 MS: 3 ChangeByte-ChangeByte-EraseBytes-
16850-
16851:thread '<unnamed>' (5366) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
16852-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
16853-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
16854-==5366== ERROR: libFuzzer: deadly signal
16855-NOTE: libFuzzer has rudimentary signal handlers.
16856-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
16857-SUMMARY: libFuzzer: deadly signal
16858-MS: 1 CrossOver-; base unit: b4b060751936593a270b19c68b092e3d420b8b09
16859-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-cdaa153ba0e8695dc7c486bc360dccc111a2638f
16860-
16861-────────────────────────────────────────────────────────────────────────────────
16862-
16863-Failing input:
16864-
16865-	artifacts/dns_hosts_parse/crash-cdaa153ba0e8695dc7c486bc360dccc111a2638f
16866-
16867-Output of `std::fmt::Debug`:
16868-
16869-	[49, 50, 48, 32, 46, 52, 42, 44, 73, 48, 73, 65, 73, 45, 73, 102, 195, 179, 195, 179, 49, 102, 46, 120, 110, 45, 45, 97, 97, 97, 97, 74, 74, 74, 74, 74, 74, 74, 97, 97, 97, 97, 97, 97, 97, 74, 74, 74, 74, 74, 74, 74, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 49, 57, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 97, 48, 48, 102, 46, 120, 110, 45, 45, 53, 48, 45, 202, 183, 81, 81, 83, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 97, 109, 112, 108, 101, 44, 98, 63, 10, 49, 44, 50, 33, 2, 2, 46, 2, 46, 2, 42, 48, 48, 48, 102, 46, 120, 49, 50, 48, 44, 48, 46, 52, 32, 73, 73, 73, 73, 45, 73, 102, 195, 179, 195, 179, 48, 102, 46, 120, 110, 45, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 92, 0, 50, 53, 54, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 54, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 0, 0, 0, 0, 0, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42, 42, 42, 0, 0, 16, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 90, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 42, 42, 42, 42, 42, 42, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 54, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 0, 0, 0, 0, 0, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 54, 14, 0, 53, 48, 45, 54, 74, 74, 74, 74, 0, 0, 0, 0, 0, 0, 33, 0, 120, 110, 45, 45, 0, 0, 0, 42, 42, 51, 0, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42, 42, 42, 0, 110, 45, 97, 97, 46, 48, 102, 46, 120, 0, 16, 14, 0, 0, 0]
16870-
16871-Reproduce with:
16872-
16873-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-cdaa153ba0e8695dc7c486bc360dccc111a2638f
16874-
16875-Minimize test case with:
16876-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.k4ASBbRtuG corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 121
```
#2582	REDUCE cov: 44 ft: 55 corp: 19/300b lim: 35 exec/s: 0 rss: 42Mb L: 14/35 MS: 1 EraseBytes-
#2630	REDUCE cov: 44 ft: 55 corp: 19/298b lim: 35 exec/s: 0 rss: 42Mb L: 18/35 MS: 3 ChangeBit-PersAutoDict-EraseBytes- DE: "\006\000\000\000\000\000\000\000"-
#2828	REDUCE cov: 44 ft: 55 corp: 19/294b lim: 35 exec/s: 0 rss: 42Mb L: 19/35 MS: 3 ChangeByte-ChangeByte-CrossOver-
#3449	REDUCE cov: 44 ft: 55 corp: 19/293b lim: 40 exec/s: 0 rss: 42Mb L: 13/35 MS: 1 EraseBytes-
#3623	REDUCE cov: 44 ft: 55 corp: 19/288b lim: 40 exec/s: 0 rss: 42Mb L: 13/35 MS: 4 CMP-EraseBytes-InsertByte-EraseBytes- DE: "\001\000\000\000\000\000\000\001"-
#3749	REDUCE cov: 44 ft: 55 corp: 19/287b lim: 40 exec/s: 0 rss: 42Mb L: 12/35 MS: 1 EraseBytes-
#3775	REDUCE cov: 44 ft: 55 corp: 19/280b lim: 40 exec/s: 0 rss: 42Mb L: 28/33 MS: 1 EraseBytes-
#4622	REDUCE cov: 44 ft: 55 corp: 19/279b lim: 45 exec/s: 0 rss: 42Mb L: 10/33 MS: 2 ChangeASCIIInt-EraseBytes-
#4679	REDUCE cov: 44 ft: 55 corp: 19/277b lim: 45 exec/s: 0 rss: 42Mb L: 16/33 MS: 2 ShuffleBytes-EraseBytes-
#5835	REDUCE cov: 44 ft: 55 corp: 19/274b lim: 55 exec/s: 0 rss: 42Mb L: 25/33 MS: 1 EraseBytes-
#6049	REDUCE cov: 44 ft: 55 corp: 19/273b lim: 55 exec/s: 0 rss: 42Mb L: 13/33 MS: 4 ChangeByte-InsertByte-ChangeByte-EraseBytes-
#6626	REDUCE cov: 44 ft: 55 corp: 19/272b lim: 60 exec/s: 0 rss: 42Mb L: 20/33 MS: 2 EraseBytes-PersAutoDict- DE: "\377\377\377\377"-
#6933	REDUCE cov: 44 ft: 55 corp: 19/271b lim: 60 exec/s: 0 rss: 42Mb L: 15/33 MS: 2 ChangeByte-EraseBytes-
#7597	REDUCE cov: 44 ft: 55 corp: 19/269b lim: 65 exec/s: 0 rss: 42Mb L: 14/33 MS: 4 ShuffleBytes-ChangeByte-ChangeBinInt-EraseBytes-
#7668	REDUCE cov: 44 ft: 55 corp: 19/268b lim: 65 exec/s: 0 rss: 42Mb L: 19/33 MS: 1 EraseBytes-
#7729	REDUCE cov: 44 ft: 58 corp: 20/324b lim: 65 exec/s: 0 rss: 42Mb L: 56/56 MS: 1 InsertRepeatedBytes-
#8177	REDUCE cov: 44 ft: 58 corp: 20/313b lim: 65 exec/s: 0 rss: 42Mb L: 45/45 MS: 3 ShuffleBytes-EraseBytes-CrossOver-
#12027	REDUCE cov: 44 ft: 58 corp: 20/310b lim: 101 exec/s: 0 rss: 42Mb L: 16/45 MS: 5 ChangeBinInt-ChangeBit-ShuffleBytes-EraseBytes-PersAutoDict- DE: "\001\000\000\000\000\000\000\001"-
#15214	REDUCE cov: 44 ft: 58 corp: 20/308b lim: 131 exec/s: 0 rss: 42Mb L: 17/45 MS: 2 ChangeBinInt-EraseBytes-
#18155	REDUCE cov: 44 ft: 58 corp: 20/306b lim: 159 exec/s: 0 rss: 42Mb L: 15/45 MS: 1 EraseBytes-
#18688	REDUCE cov: 44 ft: 61 corp: 21/433b lim: 159 exec/s: 0 rss: 42Mb L: 127/127 MS: 3 ShuffleBytes-CopyPart-InsertRepeatedBytes-
#18817	NEW    cov: 44 ft: 64 corp: 22/562b lim: 159 exec/s: 0 rss: 42Mb L: 129/129 MS: 4 InsertByte-ChangeASCIIInt-CopyPart-InsertByte-
#18833	REDUCE cov: 44 ft: 64 corp: 22/530b lim: 159 exec/s: 0 rss: 42Mb L: 97/127 MS: 1 EraseBytes-
#20424	REDUCE cov: 44 ft: 64 corp: 22/527b lim: 173 exec/s: 0 rss: 42Mb L: 124/124 MS: 1 EraseBytes-
#20936	REDUCE cov: 44 ft: 64 corp: 22/507b lim: 173 exec/s: 0 rss: 42Mb L: 104/104 MS: 2 ChangeBit-EraseBytes-
#22360	REDUCE cov: 44 ft: 64 corp: 22/501b lim: 187 exec/s: 0 rss: 42Mb L: 98/98 MS: 4 ChangeByte-ChangeBit-ChangeByte-EraseBytes-
#23221	REDUCE cov: 44 ft: 64 corp: 22/486b lim: 194 exec/s: 0 rss: 42Mb L: 82/98 MS: 1 EraseBytes-
#24467	REDUCE cov: 44 ft: 64 corp: 22/471b lim: 201 exec/s: 0 rss: 42Mb L: 67/98 MS: 1 CrossOver-
#24963	REDUCE cov: 44 ft: 64 corp: 22/465b lim: 201 exec/s: 0 rss: 42Mb L: 61/98 MS: 1 EraseBytes-
#25499	REDUCE cov: 44 ft: 64 corp: 22/458b lim: 201 exec/s: 0 rss: 42Mb L: 54/98 MS: 1 EraseBytes-
#28530	REDUCE cov: 44 ft: 64 corp: 22/453b lim: 229 exec/s: 0 rss: 42Mb L: 93/93 MS: 1 EraseBytes-
#33660	REDUCE cov: 44 ft: 64 corp: 22/451b lim: 273 exec/s: 0 rss: 42Mb L: 13/93 MS: 5 PersAutoDict-CrossOver-EraseBytes-ShuffleBytes-InsertByte- DE: "\377\377\377\377"-
#36686	REDUCE cov: 44 ft: 64 corp: 22/450b lim: 297 exec/s: 0 rss: 42Mb L: 53/93 MS: 1 EraseBytes-
#37713	REDUCE cov: 44 ft: 64 corp: 22/449b lim: 305 exec/s: 0 rss: 42Mb L: 15/93 MS: 2 ShuffleBytes-EraseBytes-
#38524	REDUCE cov: 44 ft: 64 corp: 22/448b lim: 313 exec/s: 0 rss: 42Mb L: 52/93 MS: 1 EraseBytes-
#40413	REDUCE cov: 44 ft: 64 corp: 22/443b lim: 329 exec/s: 0 rss: 42Mb L: 20/93 MS: 4 CrossOver-ChangeBit-ChangeBinInt-EraseBytes-
#45199	REDUCE cov: 44 ft: 64 corp: 22/441b lim: 369 exec/s: 0 rss: 42Mb L: 50/93 MS: 1 EraseBytes-
#45780	REDUCE cov: 44 ft: 64 corp: 22/439b lim: 369 exec/s: 0 rss: 42Mb L: 91/91 MS: 1 EraseBytes-
#62581	REDUCE cov: 44 ft: 64 corp: 22/438b lim: 531 exec/s: 0 rss: 42Mb L: 19/91 MS: 1 EraseBytes-
#69039	REDUCE cov: 44 ft: 64 corp: 22/434b lim: 594 exec/s: 0 rss: 42Mb L: 87/87 MS: 3 PersAutoDict-ChangeBit-EraseBytes- DE: "\377\377\377\377"-
#87845	REDUCE cov: 44 ft: 64 corp: 22/433b lim: 774 exec/s: 0 rss: 42Mb L: 31/87 MS: 1 EraseBytes-
#110777	REDUCE cov: 44 ft: 64 corp: 22/430b lim: 999 exec/s: 0 rss: 42Mb L: 47/87 MS: 2 InsertByte-EraseBytes-
#114721	REDUCE cov: 44 ft: 64 corp: 22/426b lim: 1036 exec/s: 0 rss: 42Mb L: 41/87 MS: 4 EraseBytes-CopyPart-ChangeBinInt-PersAutoDict- DE: "\377\377\377\377"-
#116855	REDUCE cov: 44 ft: 64 corp: 22/425b lim: 1056 exec/s: 0 rss: 42Mb L: 17/87 MS: 4 PersAutoDict-ChangeBit-ChangeBinInt-EraseBytes- DE: "\006\000\000\000\000\000\000\000"-
#179362	REDUCE cov: 44 ft: 64 corp: 22/423b lim: 1676 exec/s: 0 rss: 42Mb L: 39/87 MS: 2 EraseBytes-InsertByte-
#228280	REDUCE cov: 44 ft: 64 corp: 22/422b lim: 2155 exec/s: 0 rss: 42Mb L: 30/87 MS: 3 CopyPart-EraseBytes-ShuffleBytes-
#249193	REDUCE cov: 44 ft: 64 corp: 22/420b lim: 2353 exec/s: 0 rss: 42Mb L: 37/87 MS: 3 CrossOver-InsertByte-EraseBytes-
#250064	REDUCE cov: 44 ft: 64 corp: 22/414b lim: 2353 exec/s: 0 rss: 42Mb L: 31/87 MS: 1 EraseBytes-
#254371	REDUCE cov: 44 ft: 64 corp: 22/410b lim: 2386 exec/s: 0 rss: 42Mb L: 26/87 MS: 2 ChangeBinInt-EraseBytes-
#281989	REDUCE cov: 44 ft: 64 corp: 22/408b lim: 2650 exec/s: 0 rss: 42Mb L: 24/87 MS: 3 InsertByte-InsertByte-EraseBytes-
#316382	REDUCE cov: 44 ft: 64 corp: 22/406b lim: 2991 exec/s: 0 rss: 42Mb L: 17/87 MS: 3 CrossOver-ChangeBit-EraseBytes-
#371814	REDUCE cov: 44 ft: 64 corp: 22/404b lim: 3541 exec/s: 0 rss: 42Mb L: 85/85 MS: 2 ShuffleBytes-EraseBytes-
#385196	REDUCE cov: 44 ft: 64 corp: 22/402b lim: 3673 exec/s: 0 rss: 42Mb L: 31/85 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\001"-
#451921	REDUCE cov: 44 ft: 64 corp: 22/401b lim: 4096 exec/s: 0 rss: 42Mb L: 30/85 MS: 5 PersAutoDict-InsertByte-InsertByte-ChangeByte-EraseBytes- DE: "\001\000\000\000\000\000\000\001"-
#538294	REDUCE cov: 44 ft: 64 corp: 22/400b lim: 4096 exec/s: 0 rss: 42Mb L: 46/85 MS: 3 EraseBytes-CopyPart-CopyPart-
#541368	REDUCE cov: 44 ft: 64 corp: 22/399b lim: 4096 exec/s: 0 rss: 42Mb L: 29/85 MS: 4 PersAutoDict-ChangeBit-CopyPart-EraseBytes- DE: "\377\377\377\377"-
#565005	REDUCE cov: 44 ft: 64 corp: 22/398b lim: 4096 exec/s: 0 rss: 42Mb L: 45/85 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\001"-
#808043	REDUCE cov: 44 ft: 64 corp: 22/396b lim: 4096 exec/s: 0 rss: 42Mb L: 83/83 MS: 3 EraseBytes-ChangeBit-InsertByte-
#847540	REDUCE cov: 44 ft: 64 corp: 22/395b lim: 4096 exec/s: 0 rss: 42Mb L: 82/82 MS: 2 CopyPart-EraseBytes-
#1080832	REDUCE cov: 44 ft: 64 corp: 22/394b lim: 4096 exec/s: 0 rss: 42Mb L: 81/81 MS: 2 ChangeBinInt-EraseBytes-
#1138286	REDUCE cov: 44 ft: 64 corp: 22/391b lim: 4096 exec/s: 0 rss: 42Mb L: 21/81 MS: 4 EraseBytes-ChangeBinInt-ChangeByte-CrossOver-
#1348795	REDUCE cov: 44 ft: 64 corp: 22/390b lim: 4096 exec/s: 0 rss: 42Mb L: 80/80 MS: 4 ShuffleBytes-ChangeByte-EraseBytes-CopyPart-
#1361521	REDUCE cov: 44 ft: 64 corp: 22/389b lim: 4096 exec/s: 0 rss: 42Mb L: 79/79 MS: 1 EraseBytes-
#1414871	REDUCE cov: 44 ft: 64 corp: 22/387b lim: 4096 exec/s: 1414871 rss: 42Mb L: 77/77 MS: 1 EraseBytes-
#1442248	REDUCE cov: 44 ft: 64 corp: 22/382b lim: 4096 exec/s: 1442248 rss: 42Mb L: 26/77 MS: 2 EraseBytes-ChangeBit-
#4194304	pulse  cov: 44 ft: 64 corp: 22/382b lim: 4096 exec/s: 1398101 rss: 42Mb
#5669656	REDUCE cov: 44 ft: 64 corp: 22/380b lim: 4096 exec/s: 1417414 rss: 42Mb L: 24/77 MS: 3 ChangeBinInt-EraseBytes-ChangeBinInt-
#8388608	pulse  cov: 44 ft: 64 corp: 22/380b lim: 4096 exec/s: 1677721 rss: 42Mb
#9405634	REDUCE cov: 44 ft: 64 corp: 22/379b lim: 4096 exec/s: 1567605 rss: 42Mb L: 23/77 MS: 5 CrossOver-CrossOver-EraseBytes-EraseBytes-CopyPart-
#16777216	pulse  cov: 44 ft: 64 corp: 22/379b lim: 4096 exec/s: 1398101 rss: 42Mb
#33554432	pulse  cov: 44 ft: 64 corp: 22/379b lim: 4096 exec/s: 1398101 rss: 42Mb
#67108864	pulse  cov: 44 ft: 64 corp: 22/379b lim: 4096 exec/s: 1398101 rss: 42Mb
#134217728	pulse  cov: 44 ft: 64 corp: 22/379b lim: 4096 exec/s: 1383687 rss: 42Mb
#167227740	DONE   cov: 44 ft: 64 corp: 22/379b lim: 4096 exec/s: 1382047 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377" # Uses: 5145619
"\006\000\000\000\000\000\000\000" # Uses: 4994075
"\001\000\000\000\000\000\000\001" # Uses: 4998422
###### End of recommended dictionary. ######
Done 167227740 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.k4ASBbRtuG corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.kDVIhcPXuF corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 122
```
#18306147	REDUCE cov: 245 ft: 677 corp: 125/14115b lim: 4096 exec/s: 196840 rss: 42Mb L: 95/1538 MS: 3 ChangeBit-EraseBytes-EraseBytes-
#18323269	REDUCE cov: 245 ft: 677 corp: 125/14113b lim: 4096 exec/s: 194928 rss: 42Mb L: 93/1538 MS: 2 ChangeByte-EraseBytes-
#18430962	REDUCE cov: 245 ft: 677 corp: 125/14098b lim: 4096 exec/s: 196074 rss: 42Mb L: 49/1538 MS: 3 CrossOver-ChangeBinInt-EraseBytes-
#18661369	REDUCE cov: 245 ft: 677 corp: 125/14080b lim: 4096 exec/s: 196435 rss: 42Mb L: 1520/1520 MS: 2 CopyPart-EraseBytes-
#18959024	REDUCE cov: 245 ft: 677 corp: 125/14072b lim: 4096 exec/s: 195453 rss: 42Mb L: 128/1520 MS: 5 ChangeBit-EraseBytes-ChangeASCIIInt-InsertByte-PersAutoDict- DE: "\003www\006`oogle\003com\000\000\001\000\001"-
#18965580	REDUCE cov: 245 ft: 677 corp: 125/14070b lim: 4096 exec/s: 195521 rss: 42Mb L: 64/1520 MS: 1 EraseBytes-
#19046258	REDUCE cov: 245 ft: 677 corp: 125/14060b lim: 4096 exec/s: 196353 rss: 42Mb L: 39/1520 MS: 3 ChangeByte-EraseBytes-EraseBytes-
#19086104	REDUCE cov: 245 ft: 677 corp: 125/14058b lim: 4096 exec/s: 196763 rss: 42Mb L: 37/1520 MS: 1 EraseBytes-
#19132457	REDUCE cov: 245 ft: 677 corp: 125/14041b lim: 4096 exec/s: 195229 rss: 42Mb L: 20/1520 MS: 3 EraseBytes-ChangeBit-InsertByte-
#19177758	REDUCE cov: 245 ft: 677 corp: 125/14037b lim: 4096 exec/s: 195691 rss: 42Mb L: 103/1520 MS: 1 EraseBytes-
#19243712	REDUCE cov: 245 ft: 677 corp: 125/14032b lim: 4096 exec/s: 196364 rss: 42Mb L: 105/1520 MS: 4 InsertByte-CopyPart-EraseBytes-InsertByte-
#19330760	REDUCE cov: 245 ft: 677 corp: 125/14029b lim: 4096 exec/s: 195260 rss: 42Mb L: 125/1520 MS: 3 ChangeByte-ChangeBinInt-EraseBytes-
#19651784	REDUCE cov: 245 ft: 677 corp: 125/14016b lim: 4096 exec/s: 196517 rss: 42Mb L: 71/1520 MS: 4 ChangeBit-EraseBytes-CopyPart-InsertByte-
#19682573	REDUCE cov: 245 ft: 677 corp: 125/14011b lim: 4096 exec/s: 196825 rss: 42Mb L: 15/1520 MS: 4 ShuffleBytes-EraseBytes-ChangeBinInt-InsertByte-
#19793114	REDUCE cov: 245 ft: 677 corp: 125/14005b lim: 4096 exec/s: 195971 rss: 42Mb L: 119/1520 MS: 1 EraseBytes-
#19908752	REDUCE cov: 245 ft: 677 corp: 125/13998b lim: 4096 exec/s: 195183 rss: 42Mb L: 5/1520 MS: 3 ChangeBit-EraseBytes-EraseBytes-
#20003063	REDUCE cov: 245 ft: 677 corp: 125/13997b lim: 4096 exec/s: 196108 rss: 42Mb L: 4/1520 MS: 1 EraseBytes-
#21301606	REDUCE cov: 245 ft: 677 corp: 125/13996b lim: 4096 exec/s: 195427 rss: 42Mb L: 43/1520 MS: 3 EraseBytes-PersAutoDict-ChangeBit- DE: "\001\000\000\000\000\000\000\000"-
#21307626	REDUCE cov: 245 ft: 677 corp: 125/13995b lim: 4096 exec/s: 195482 rss: 42Mb L: 42/1520 MS: 5 ChangeBinInt-CopyPart-ShuffleBytes-ChangeBit-EraseBytes-
#21316839	REDUCE cov: 245 ft: 677 corp: 125/13992b lim: 4096 exec/s: 195567 rss: 42Mb L: 39/1520 MS: 3 InsertByte-EraseBytes-PersAutoDict- DE: "\207\001\000\000\000\000\000\000"-
#22357538	REDUCE cov: 245 ft: 677 corp: 125/13991b lim: 4096 exec/s: 196118 rss: 42Mb L: 40/1520 MS: 4 ShuffleBytes-CopyPart-EraseBytes-EraseBytes-
#22358806	REDUCE cov: 245 ft: 677 corp: 125/13987b lim: 4096 exec/s: 196129 rss: 42Mb L: 115/1520 MS: 3 ChangeByte-EraseBytes-PersAutoDict- DE: "\010w\304we\003co\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001m\000\000\001\000\001"-
#22385856	REDUCE cov: 245 ft: 677 corp: 125/13985b lim: 4096 exec/s: 196367 rss: 42Mb L: 23/1520 MS: 5 EraseBytes-ChangeByte-ChangeBit-PersAutoDict-ShuffleBytes- DE: "\355\377\377\377"-
#22578607	REDUCE cov: 245 ft: 677 corp: 125/13967b lim: 4096 exec/s: 196335 rss: 42Mb L: 97/1520 MS: 1 EraseBytes-
#22648079	REDUCE cov: 245 ft: 677 corp: 125/13962b lim: 4096 exec/s: 196939 rss: 42Mb L: 129/1520 MS: 2 ChangeASCIIInt-EraseBytes-
#22758961	REDUCE cov: 245 ft: 677 corp: 125/13957b lim: 4096 exec/s: 196197 rss: 42Mb L: 124/1520 MS: 2 InsertByte-EraseBytes-
#22759003	REDUCE cov: 245 ft: 677 corp: 125/13947b lim: 4096 exec/s: 196198 rss: 42Mb L: 87/1520 MS: 2 InsertByte-EraseBytes-
#23044030	REDUCE cov: 245 ft: 677 corp: 125/13945b lim: 4096 exec/s: 196957 rss: 42Mb L: 69/1520 MS: 2 ShuffleBytes-EraseBytes-
#23104922	REDUCE cov: 245 ft: 677 corp: 125/13943b lim: 4096 exec/s: 195804 rss: 42Mb L: 31/1520 MS: 2 InsertRepeatedBytes-EraseBytes-
#23568560	REDUCE cov: 245 ft: 677 corp: 125/13941b lim: 4096 exec/s: 196404 rss: 42Mb L: 85/1520 MS: 3 ChangeByte-CopyPart-EraseBytes-
#23655045	DONE   cov: 245 ft: 677 corp: 125/13941b lim: 4096 exec/s: 195496 rss: 42Mb
###### Recommended dictionary. ######
"\377\377" # Uses: 51774
"\377\377\377\377" # Uses: 52107
"\000\000" # Uses: 52511
"\377\377\377\377\377\377\377\007" # Uses: 51741
"\000\000\000\000\000\000\000\000" # Uses: 51828
"\000\000\000\000" # Uses: 51994
"D\000" # Uses: 52008
"\001\000\000\000" # Uses: 51699
"\007\000\000\000\000\000\000\000" # Uses: 51559
"\355\377\377\377" # Uses: 51741
"\000\000\000\366" # Uses: 52161
"\004name\004test\000\000\034\000\001" # Uses: 51613
"\015\000\000\000\000\000\000\000" # Uses: 51717
"\001\000\000\000\000\000\000\005" # Uses: 51746
"\003www\006google\003c\177m\000\000\001\000\001" # Uses: 51712
"L\000\000\000\000\000\000\000" # Uses: 51347
"\003www\006`oogle\003com\000\000\001\000\001" # Uses: 51193
"\000\000\000\232" # Uses: 51553
"\003www\006google\003com\000\000\001\000\001" # Uses: 51132
"\030\000\000\000\000\000\000\000" # Uses: 51389
"\001\000\000\000\000\000\000T" # Uses: 51440
"\315\377\377\377" # Uses: 51099
"\305\026\001\000\000\000\000\000" # Uses: 51342
"\377\377\377\377\377\377\3771" # Uses: 51407
"\001\000\000\000\000\000\000I" # Uses: 51441
"\000\000\000\357" # Uses: 51013
"\377\377\377\377\377\377\377\001" # Uses: 51062
"/\000" # Uses: 50774
"\000\000\000\000\000\000\000\330" # Uses: 50857
"c\000\000\000\000\000\000\000" # Uses: 49967
"\223\000" # Uses: 49416
"\003\000ww\006google\003com\000\000\001\000\001" # Uses: 49151
"\000\001\000\000\000\000\000\000" # Uses: 49458
"\001\000\000\013" # Uses: 49466
"\377\377\377\004" # Uses: 47944
"\003www\006googhe\003com\000\000\001\000\001" # Uses: 43861
"\207\001\000\000\000\000\000\000" # Uses: 41665
"\004name\004test\000p\034\000\001" # Uses: 41263
"\010w\304we\003co\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001m\000\000\001\000\001" # Uses: 39497
".\000\000\000\000\000\000\000" # Uses: 35329
"\010ww~e\003co\374\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001\001m\000\000\001\000\001" # Uses: 31367
"\003www\006gkogle\003com\000\000\001\000\001" # Uses: 31019
"\001\000\000\000\000\000\000\000" # Uses: 29646
"\005\000\000\000" # Uses: 27020
"\010\000\000\000" # Uses: 25877
"p\000" # Uses: 22283
###### End of recommended dictionary. ######
Done 23655045 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.kDVIhcPXuF corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.YflqqpmVc7 corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#2234104	REDUCE cov: 101 ft: 259 corp: 56/1090b lim: 4096 exec/s: 1117052 rss: 42Mb L: 50/132 MS: 1 EraseBytes-
#2454041	NEW    cov: 101 ft: 263 corp: 57/1139b lim: 4096 exec/s: 1227020 rss: 42Mb L: 49/132 MS: 2 ShuffleBytes-CopyPart-
#3091924	REDUCE cov: 101 ft: 263 corp: 57/1136b lim: 4096 exec/s: 1545962 rss: 42Mb L: 11/132 MS: 3 EraseBytes-ChangeBit-ChangeBinInt-
#3109908	REDUCE cov: 101 ft: 263 corp: 57/1134b lim: 4096 exec/s: 1554954 rss: 42Mb L: 4/132 MS: 4 InsertByte-ChangeByte-ChangeBit-EraseBytes-
#3112405	REDUCE cov: 101 ft: 263 corp: 57/1129b lim: 4096 exec/s: 1556202 rss: 42Mb L: 6/132 MS: 2 PersAutoDict-EraseBytes- DE: "\011\000"-
#3184066	REDUCE cov: 101 ft: 263 corp: 57/1128b lim: 4096 exec/s: 1061355 rss: 42Mb L: 49/132 MS: 1 EraseBytes-
#3271127	REDUCE cov: 101 ft: 263 corp: 57/1127b lim: 4096 exec/s: 1090375 rss: 42Mb L: 45/132 MS: 1 EraseBytes-
#3451683	REDUCE cov: 101 ft: 263 corp: 57/1126b lim: 4096 exec/s: 1150561 rss: 42Mb L: 5/132 MS: 1 EraseBytes-
#3890889	NEW    cov: 101 ft: 267 corp: 58/1175b lim: 4096 exec/s: 1296963 rss: 42Mb L: 49/132 MS: 1 CopyPart-
#4194304	pulse  cov: 101 ft: 267 corp: 58/1175b lim: 4096 exec/s: 1048576 rss: 42Mb
#4324855	NEW    cov: 101 ft: 271 corp: 59/1224b lim: 4096 exec/s: 1081213 rss: 42Mb L: 49/132 MS: 1 CopyPart-
#4663098	REDUCE cov: 101 ft: 271 corp: 59/1223b lim: 4096 exec/s: 1165774 rss: 42Mb L: 4/132 MS: 3 PersAutoDict-EraseBytes-ChangeBit- DE: "\000\006"-
#6441460	NEW    cov: 101 ft: 286 corp: 60/1288b lim: 4096 exec/s: 1073576 rss: 42Mb L: 65/132 MS: 2 CopyPart-ChangeByte-
#6597605	NEW    cov: 101 ft: 287 corp: 61/1440b lim: 4096 exec/s: 1099600 rss: 42Mb L: 152/152 MS: 5 CrossOver-ChangeBit-CopyPart-InsertByte-CrossOver-
#6602956	REDUCE cov: 101 ft: 287 corp: 61/1419b lim: 4096 exec/s: 1100492 rss: 42Mb L: 131/132 MS: 1 EraseBytes-
#6604699	REDUCE cov: 101 ft: 287 corp: 61/1390b lim: 4096 exec/s: 1100783 rss: 42Mb L: 102/132 MS: 3 ShuffleBytes-ChangeBinInt-EraseBytes-
#6633012	REDUCE cov: 101 ft: 287 corp: 61/1375b lim: 4096 exec/s: 1105502 rss: 42Mb L: 87/132 MS: 3 ChangeBinInt-InsertByte-EraseBytes-
#6678259	REDUCE cov: 101 ft: 287 corp: 61/1357b lim: 4096 exec/s: 1113043 rss: 42Mb L: 69/132 MS: 2 ChangeByte-EraseBytes-
#6763705	NEW    cov: 101 ft: 288 corp: 62/1422b lim: 4096 exec/s: 1127284 rss: 42Mb L: 65/132 MS: 1 CopyPart-
#7121625	REDUCE cov: 101 ft: 288 corp: 62/1420b lim: 4096 exec/s: 1017375 rss: 42Mb L: 67/132 MS: 5 ChangeBinInt-ChangeBit-ChangeByte-ShuffleBytes-EraseBytes-
#7691152	REDUCE cov: 101 ft: 288 corp: 62/1419b lim: 4096 exec/s: 1098736 rss: 42Mb L: 66/132 MS: 2 CopyPart-EraseBytes-
#8388608	pulse  cov: 101 ft: 288 corp: 62/1419b lim: 4096 exec/s: 1048576 rss: 42Mb
#8401534	REDUCE cov: 101 ft: 288 corp: 62/1418b lim: 4096 exec/s: 1050191 rss: 42Mb L: 65/132 MS: 2 ChangeByte-EraseBytes-
#8978982	REDUCE cov: 101 ft: 288 corp: 62/1417b lim: 4096 exec/s: 1122372 rss: 42Mb L: 20/132 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#9763836	REDUCE cov: 101 ft: 288 corp: 62/1416b lim: 4096 exec/s: 1084870 rss: 42Mb L: 29/132 MS: 4 ChangeBit-ChangeBit-ChangeByte-EraseBytes-
#10302467	REDUCE cov: 101 ft: 288 corp: 62/1414b lim: 4096 exec/s: 1030246 rss: 42Mb L: 27/132 MS: 1 EraseBytes-
#11219160	REDUCE cov: 101 ft: 288 corp: 62/1408b lim: 4096 exec/s: 1019923 rss: 42Mb L: 43/132 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#14969681	REDUCE cov: 101 ft: 288 corp: 62/1407b lim: 4096 exec/s: 997978 rss: 42Mb L: 26/132 MS: 1 EraseBytes-
#16777216	pulse  cov: 101 ft: 288 corp: 62/1407b lim: 4096 exec/s: 986895 rss: 42Mb
#19351775	REDUCE cov: 101 ft: 288 corp: 62/1405b lim: 4096 exec/s: 967588 rss: 42Mb L: 19/132 MS: 4 ChangeByte-ChangeBinInt-ChangeBit-EraseBytes-
#20719175	REDUCE cov: 101 ft: 288 corp: 62/1393b lim: 4096 exec/s: 986627 rss: 42Mb L: 37/132 MS: 5 ChangeBinInt-ChangeByte-ChangeBit-CrossOver-EraseBytes-
#27078542	REDUCE cov: 101 ft: 288 corp: 62/1391b lim: 4096 exec/s: 967090 rss: 42Mb L: 19/132 MS: 2 CrossOver-EraseBytes-
#29798380	REDUCE cov: 101 ft: 288 corp: 62/1390b lim: 4096 exec/s: 961238 rss: 42Mb L: 18/132 MS: 3 EraseBytes-ChangeBit-CopyPart-
#33554432	pulse  cov: 101 ft: 288 corp: 62/1390b lim: 4096 exec/s: 958698 rss: 42Mb
#37113605	REDUCE cov: 101 ft: 288 corp: 62/1383b lim: 4096 exec/s: 951630 rss: 42Mb L: 30/132 MS: 5 ChangeBit-EraseBytes-EraseBytes-CopyPart-CrossOver-
#37260969	REDUCE cov: 101 ft: 288 corp: 62/1382b lim: 4096 exec/s: 955409 rss: 42Mb L: 20/132 MS: 4 ChangeByte-ShuffleBytes-ChangeBit-EraseBytes-
#41599222	REDUCE cov: 101 ft: 288 corp: 62/1379b lim: 4096 exec/s: 945436 rss: 42Mb L: 40/132 MS: 3 ChangeByte-EraseBytes-ChangeByte-
#41877030	NEW    cov: 101 ft: 295 corp: 63/1501b lim: 4096 exec/s: 951750 rss: 42Mb L: 122/132 MS: 3 ChangeByte-ChangeBit-CrossOver-
#42018591	REDUCE cov: 101 ft: 295 corp: 63/1497b lim: 4096 exec/s: 933746 rss: 42Mb L: 118/132 MS: 1 EraseBytes-
#42079977	REDUCE cov: 101 ft: 295 corp: 63/1495b lim: 4096 exec/s: 935110 rss: 42Mb L: 116/132 MS: 1 EraseBytes-
#45022699	REDUCE cov: 101 ft: 295 corp: 63/1492b lim: 4096 exec/s: 937972 rss: 42Mb L: 27/132 MS: 2 EraseBytes-ChangeBinInt-
#48712815	REDUCE cov: 101 ft: 295 corp: 63/1491b lim: 4096 exec/s: 936784 rss: 42Mb L: 115/132 MS: 1 EraseBytes-
#51649327	REDUCE cov: 101 ft: 297 corp: 64/1606b lim: 4096 exec/s: 939078 rss: 42Mb L: 115/132 MS: 2 ChangeBit-CopyPart-
#52395038	REDUCE cov: 101 ft: 304 corp: 65/1721b lim: 4096 exec/s: 935625 rss: 42Mb L: 115/132 MS: 1 CopyPart-
#52398672	REDUCE cov: 101 ft: 304 corp: 65/1711b lim: 4096 exec/s: 935690 rss: 42Mb L: 13/132 MS: 4 EraseBytes-EraseBytes-ChangeBinInt-CrossOver-
#52508950	REDUCE cov: 101 ft: 304 corp: 65/1710b lim: 4096 exec/s: 937659 rss: 42Mb L: 12/132 MS: 3 CMP-ChangeBit-EraseBytes- DE: "\300\000\000\032"-
#52530886	REDUCE cov: 101 ft: 304 corp: 65/1705b lim: 4096 exec/s: 938051 rss: 42Mb L: 7/132 MS: 1 EraseBytes-
#53106294	REDUCE cov: 101 ft: 304 corp: 65/1704b lim: 4096 exec/s: 931689 rss: 42Mb L: 6/132 MS: 1 EraseBytes-
#53353385	REDUCE cov: 101 ft: 311 corp: 66/1819b lim: 4096 exec/s: 936024 rss: 42Mb L: 115/132 MS: 1 CrossOver-
#53386301	NEW    cov: 101 ft: 312 corp: 67/1934b lim: 4096 exec/s: 936601 rss: 42Mb L: 115/132 MS: 1 ChangeBinInt-
#53843862	NEW    cov: 101 ft: 314 corp: 68/2049b lim: 4096 exec/s: 944629 rss: 42Mb L: 115/132 MS: 1 CopyPart-
#56501511	NEW    cov: 101 ft: 315 corp: 69/2189b lim: 4096 exec/s: 941691 rss: 42Mb L: 140/140 MS: 1 CrossOver-
#56582932	REDUCE cov: 101 ft: 315 corp: 69/2178b lim: 4096 exec/s: 943048 rss: 42Mb L: 129/132 MS: 1 EraseBytes-
#57077023	REDUCE cov: 101 ft: 315 corp: 69/2174b lim: 4096 exec/s: 935688 rss: 42Mb L: 125/132 MS: 1 EraseBytes-
#58082354	REDUCE cov: 101 ft: 315 corp: 69/2169b lim: 4096 exec/s: 936812 rss: 42Mb L: 120/132 MS: 1 EraseBytes-
#58331409	REDUCE cov: 101 ft: 315 corp: 69/2164b lim: 4096 exec/s: 940829 rss: 42Mb L: 115/132 MS: 5 CopyPart-ChangeBit-ChangeBinInt-ShuffleBytes-EraseBytes-
#60390659	REDUCE cov: 101 ft: 315 corp: 69/2161b lim: 4096 exec/s: 943604 rss: 42Mb L: 24/132 MS: 5 ChangeBinInt-ChangeBinInt-CrossOver-ShuffleBytes-EraseBytes-
#67108864	pulse  cov: 101 ft: 315 corp: 69/2161b lim: 4096 exec/s: 945195 rss: 42Mb
#69646487	REDUCE cov: 101 ft: 315 corp: 69/2159b lim: 4096 exec/s: 954061 rss: 42Mb L: 22/132 MS: 3 EraseBytes-ChangeBit-ChangeBit-
#71921152	REDUCE cov: 101 ft: 315 corp: 69/2156b lim: 4096 exec/s: 958948 rss: 42Mb L: 19/132 MS: 5 ShuffleBytes-ChangeBit-CopyPart-ChangeBinInt-EraseBytes-
#76560092	REDUCE cov: 101 ft: 315 corp: 69/2149b lim: 4096 exec/s: 957001 rss: 42Mb L: 12/132 MS: 5 PersAutoDict-ShuffleBytes-EraseBytes-ChangeBit-ChangeByte- DE: "\000\006"-
#80229624	REDUCE cov: 101 ft: 315 corp: 69/2146b lim: 4096 exec/s: 966621 rss: 42Mb L: 9/132 MS: 2 EraseBytes-ChangeBinInt-
#82513146	REDUCE cov: 101 ft: 315 corp: 69/2143b lim: 4096 exec/s: 959455 rss: 42Mb L: 6/132 MS: 2 ChangeBinInt-EraseBytes-
#90042736	REDUCE cov: 101 ft: 315 corp: 69/2133b lim: 4096 exec/s: 968201 rss: 42Mb L: 8/132 MS: 5 ShuffleBytes-EraseBytes-ChangeBit-EraseBytes-CrossOver-
#119727106	DONE   cov: 101 ft: 315 corp: 69/2133b lim: 4096 exec/s: 989480 rss: 42Mb
###### Recommended dictionary. ######
"\000\000\000\000" # Uses: 976685
"\000\000\000\000\000\000\000\000" # Uses: 952747
"\016\000" # Uses: 983624
"\001\000\000#" # Uses: 975510
"\021\000\000 " # Uses: 975657
"\000\020" # Uses: 982710
"\012\000\000\000\000\000\000\000" # Uses: 947436
"\011\000" # Uses: 973459
"1\000\000\000\000\000\000\000" # Uses: 928724
"\015\000\000\000\000\000\000\000" # Uses: 929340
"\000\006" # Uses: 957745
"\300\000\000\032" # Uses: 522000
###### End of recommended dictionary. ######
Done 119727106 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.YflqqpmVc7 corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.db8ehFfCUm corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
"\200\000\000\000\000\000\000\000" # Uses: 1037
"\001\000\000\000\000\000\000\317" # Uses: 984
"\001\352\377\377" # Uses: 988
"\000\024" # Uses: 974
"\016\000\000\000\000\000\000\000" # Uses: 992
"\377\272" # Uses: 959
"\001\000\000\000" # Uses: 944
"\220\000\000\000\000\000\000\000" # Uses: 1012
"\033\000\000\000\000\000\000\000" # Uses: 1010
"\001\001\000\000" # Uses: 914
"\000A\000\000" # Uses: 940
"\001\000\000\000\000\000\000\003" # Uses: 927
"#\000" # Uses: 930
"\001\000\000\000\000\000\000_" # Uses: 995
"l\000\000\000\000\000\000\000" # Uses: 956
"\000\000\001\000" # Uses: 971
"0Jf\377" # Uses: 934
"\005\000\000\000\000\000\000\000" # Uses: 950
"4\020\340\377" # Uses: 937
"\000\000\000\000\000\000\000\031" # Uses: 870
"*\001\377\377" # Uses: 902
"\011\000" # Uses: 903
"\001\000\000\013" # Uses: 848
"\020\000\000\000\000\000\000\000" # Uses: 830
"\000\251\021\027" # Uses: 887
"\001\014\000\000\000\000\000\000" # Uses: 825
"\006\000\000\000\000\000\000\000" # Uses: 770
"\000\000\000\000\000\000\000\004" # Uses: 805
"*\000\000\000" # Uses: 793
"\377\240D\\" # Uses: 823
"\021\000" # Uses: 821
"\377P" # Uses: 793
"\001\000\000\022" # Uses: 810
"\377\377\377\002" # Uses: 768
"\006\000" # Uses: 775
"-\000" # Uses: 785
"\001\000\000\000\000\000\000@" # Uses: 720
"\377\025" # Uses: 756
"\000\000\000\000\000\000\000G" # Uses: 756
"\377\377\000\000" # Uses: 751
"\000J" # Uses: 733
"\024\000\000\000" # Uses: 693
"\000\001" # Uses: 702
"\007\000\000\000\000\000\000\000" # Uses: 694
"\023\000\000\000" # Uses: 672
"\000\263" # Uses: 704
"\015\000\000\000" # Uses: 704
"\000\003" # Uses: 646
"\000\000\000\026" # Uses: 657
"\000\000\000\000\000\000\000\003" # Uses: 673
"\005\000" # Uses: 649
"\377\033" # Uses: 653
"\000R" # Uses: 609
"P\000\000\000" # Uses: 649
"\001\000\000\000\000\000\000\034" # Uses: 561
"\377\377\377&" # Uses: 622
"\000\000\000\000\000\000\0003" # Uses: 561
"\013\000" # Uses: 536
"]\000\000\000" # Uses: 546
"\377\377\377\377\377\377\377\276" # Uses: 470
"\001\000\000\000\000\000\000\334" # Uses: 418
"\000\350" # Uses: 408
"\360\221\004\000\000\000\000\000" # Uses: 397
"\377\013" # Uses: 410
"WUUUUUU\005" # Uses: 406
"y\000\000\000\000\000\000\000" # Uses: 372
"\000\025" # Uses: 365
"\005\222I$\222I$\222" # Uses: 334
"zY\375\377" # Uses: 272
"\223\000" # Uses: 290
"\011\000\000\000" # Uses: 246
"\324\000\000\000\000\000\000\000" # Uses: 231
"\377\377\277\377" # Uses: 238
"\001\010" # Uses: 197
"\000\000\000\000\000\000\0007" # Uses: 198
"\001\000\000\005" # Uses: 147
"\000\000\000\020" # Uses: 114
"I\000\000\000" # Uses: 66
###### End of recommended dictionary. ######
Done 1901522 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.db8ehFfCUm corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.rTWy4vH71O corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"\022\000" # Uses: 270
"\225\000\000\000\000\000\000\000" # Uses: 254
">\000\000\000" # Uses: 220
"\000\000\000\000\000\000\000\015" # Uses: 239
"/\007\007\007\007\007\007" # Uses: 253
"\006\000" # Uses: 233
"\007\027\007\007\007\007\007" # Uses: 245
"\007\007te,\007\007" # Uses: 209
"\004\000\000\000" # Uses: 213
"\377\377\377\177" # Uses: 235
"g=Hh" # Uses: 258
"\377\\" # Uses: 239
"\001\032" # Uses: 221
"\007\007\007/\007\007\007" # Uses: 209
"d\000" # Uses: 210
"\007\007\007\007\007\013\007" # Uses: 207
"\377\377\377\377\377\377\377\020" # Uses: 203
"\001\000\000\200" # Uses: 226
"\007\007\007\007\007\007\013" # Uses: 221
"\013\013\013\013\361\013\013\013\013\013\013" # Uses: 197
"\001\000\000\000\000\000\000\004" # Uses: 187
"\377\377\377\377\377\014\362U" # Uses: 220
"\007\007\000\000\000\000\000" # Uses: 193
"\242\012\000\000" # Uses: 181
"\001\000\000\000\000\000\0004" # Uses: 204
"8\000\000\000\000\000\000\000" # Uses: 149
";\000" # Uses: 189
"\000\000\000\000\000\000\000\003" # Uses: 158
"\013\013\013\013\013#\013\013\013\013\013" # Uses: 177
"\375\000\000\000" # Uses: 188
"\000\000" # Uses: 168
"\013\000\000\000\000\000\000\000" # Uses: 185
"\216\216\216\216\216\216\216\216\216\216\216" # Uses: 171
"\001\000\000\000\000\000\016\207" # Uses: 150
"\367\377\377\377\377\377\377\177" # Uses: 138
"\017\000\000\000\000\000\000\000" # Uses: 168
"\001V" # Uses: 152
"\001\000\000\000\000\000\000L" # Uses: 149
"\013\013\377\377\377\377\377\377\377\005\013" # Uses: 147
"\020\000\000\000\000\000\000\000" # Uses: 132
"\006\007\007\007\007\007\007" # Uses: 171
"\007\007\007\007\027\007\007" # Uses: 151
"\007/\007\007\007\007\007" # Uses: 154
"!\000\000\000\000\000\000\000" # Uses: 143
"\377\034" # Uses: 145
"\001\001\000\000\013\013!\000\000\000\000" # Uses: 143
"\013\013\013\013\221\013\013\013\013\013\013" # Uses: 133
"\013\013\013\361\013\013\013\013\013\013\013" # Uses: 147
"\025\000\000\000" # Uses: 98
"\377A" # Uses: 116
"\013\013\013\013\013\013\013\013\013\013#" # Uses: 134
"\017\000" # Uses: 129
"\007\007\007\007\007\027\007" # Uses: 95
"/i\222\233\232\211.html" # Uses: 106
"\\t\321E\027]t\001" # Uses: 102
";\000\000\000" # Uses: 104
"\000\000\000\000\000\000\000|" # Uses: 111
"\007\000\000\000\000\000\007" # Uses: 93
"\014\000\000\000\000\000\000\000" # Uses: 85
"\007\000" # Uses: 68
"u\013\013\013\013\013\013\013\013\013\013" # Uses: 82
"\000\000\000\000\000\000\000\020" # Uses: 80
"\037\000\000\000\000\000\000\000" # Uses: 76
"\001\000\000\000\000\000\003\000" # Uses: 72
"\001\000\000\000\000\000\000 " # Uses: 71
"\001\000\000\000" # Uses: 78
"\007\007\007\007\000\000\000" # Uses: 63
"\004\000" # Uses: 51
"\007\377\377\377\377\377\377" # Uses: 45
"\001\000\000\000\000\000\000\016" # Uses: 41
"\000\200" # Uses: 39
"\377\377\377\031" # Uses: 35
"\377\377\377\377\377\377\377\003" # Uses: 26
"\377\177" # Uses: 14
"\001\000\000\001" # Uses: 25
"\030\000" # Uses: 13
"(\000\000\000" # Uses: 3
"\013\216\216\216\216\216\216\216\216\216\214" # Uses: 0
###### End of recommended dictionary. ######
Done 1534260 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.rTWy4vH71O corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.li8ols8Ab2 corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\370\003\011\000" # Uses: 791
"=\377" # Uses: 782
"\314\377\001\000" # Uses: 775
"\010\000\000\000\000\000\000\000" # Uses: 781
"\001\000\000\000\000\000\000O" # Uses: 756
"\035\377\377\000" # Uses: 766
"\377\377\013\277" # Uses: 789
"\021\000" # Uses: 742
"\001\000\000G" # Uses: 744
"\001\000\000\000\000\000\000 " # Uses: 707
"\025\000\000\000\000\000\000\000" # Uses: 689
"\000\332" # Uses: 688
"\376\001\000\000\000\000\000\000" # Uses: 724
"\006UUUUUUU" # Uses: 704
"\000\000\000\002" # Uses: 663
"\004\001" # Uses: 684
"\000\000\000\000\000\000\000\002" # Uses: 681
"\002&" # Uses: 644
"\005\000\000\000\000\000\000\000" # Uses: 665
"\001\203" # Uses: 651
"\235\000\000\000\000\000\000\000" # Uses: 661
"\027\010\000\000\000\000\000\000" # Uses: 595
"\362\374\000\000" # Uses: 585
"\000\331X\265" # Uses: 630
"\011\000" # Uses: 597
"\377\377\377\377\377\377\377c" # Uses: 587
"\377\377\377\377\377\377\377\264" # Uses: 553
"\000\000\000\000\000\000\000\001" # Uses: 539
"\377\377\377\377\377\377\377\234" # Uses: 558
"\036\006\000\000\000\000\000\000" # Uses: 544
"\007\000\000\000" # Uses: 563
"\000\000\000\000\000\000\0007" # Uses: 508
"O\001\000\000\000\000\000\000" # Uses: 504
"\241\000\000\000\000\000\000\000" # Uses: 474
"I\000\000\000\000\000\000\000" # Uses: 527
"\377\377\377\377\377\377\377\003" # Uses: 487
"h\000\000\000\000\000\000\000" # Uses: 491
"\000\000;\316" # Uses: 502
"\000\000\000N" # Uses: 444
"\377\377\377\377\377\377\377\005" # Uses: 461
"\360\320" # Uses: 438
"\001\004\000\000\000\000\000\000" # Uses: 470
"\010\000" # Uses: 410
"\000\000\000\024" # Uses: 471
"\377\377,\227" # Uses: 419
"\000\000\000\000\000\000\000\010" # Uses: 415
"\344\007" # Uses: 402
"\000\000\000\000\000\000\0004" # Uses: 430
"@\000\000\000\000\000\000\000" # Uses: 427
"\377\377\377\377\377\377\377\000" # Uses: 409
"X-\000\000" # Uses: 390
"\267\377\376\000" # Uses: 377
"\377\377\377\377\377\377\377\266" # Uses: 364
"c\002\001\000" # Uses: 344
"\001\011" # Uses: 327
"\00043\377" # Uses: 298
"\246\372\001\000" # Uses: 327
"\220\377\377\000" # Uses: 286
"\365\000\000\000\000\000\000\000" # Uses: 281
"\02054\000" # Uses: 263
"\302\377" # Uses: 234
"\012\000\000\000" # Uses: 243
"\001\022" # Uses: 198
"\377\001bP" # Uses: 211
"\000\000\001\034" # Uses: 162
"\001\000\000\000\000\000\004\010" # Uses: 159
"e\002\000\000" # Uses: 149
"\001\000\000\000\000\000\000\020" # Uses: 145
"\022\000" # Uses: 142
"TUUUUUU\005" # Uses: 143
"\377\377\377\377\377\377\0137" # Uses: 135
"\377~" # Uses: 130
"\343\003" # Uses: 132
"\215\004" # Uses: 99
"\001\000\005l" # Uses: 105
"\301\007\000\000" # Uses: 47
"\345lb\000" # Uses: 38
"\232\017\000\000\000\000\000\000" # Uses: 1
###### End of recommended dictionary. ######
Done 1451550 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.li8ols8Ab2 corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.ttZNxw5bSL corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 122
```
"\265\004" # Uses: 428
"\275\002\000\000\000\000\000\000" # Uses: 439
"UTH\000" # Uses: 435
"\000\000\000\021" # Uses: 433
"\001\000\000\000\000\000\000L" # Uses: 408
"\000\000\000\000\000\000\000\020" # Uses: 411
"\377\377\377\003" # Uses: 413
"\001\000" # Uses: 417
"\377\377\377\377\377\377\377\007" # Uses: 389
"\033\004\000\000\000\000\000\000" # Uses: 411
"\001\000\000\000\000\000\000\273" # Uses: 360
"B\001\000\000\000\000\000\000" # Uses: 427
"!\000\000\000\000\000\000\000" # Uses: 457
"\001\000\004\250" # Uses: 380
"%\000\000\000\000\000\000\000" # Uses: 366
"\005UUUUUUU" # Uses: 406
"\003\343" # Uses: 323
"\001\000\000\000\000\000\000%" # Uses: 356
"\362\003" # Uses: 393
"\000\002" # Uses: 333
"\252\004" # Uses: 369
"J\000\000\000\000\000\000\000" # Uses: 325
"\000\000\014\260" # Uses: 332
"\025\000" # Uses: 308
"\377\377\377\377\377\377\377\022" # Uses: 363
"\012\252\252\252\252\252\252\252" # Uses: 278
"\023\000\000\000" # Uses: 334
"\007\236" # Uses: 353
"\010\006\000\000" # Uses: 321
"\000\000\000\000\000\000\000M" # Uses: 326
"X\000\000\000\000\000\000\000" # Uses: 331
"\355\000\000\000" # Uses: 311
"\001\000\000\000\000\000\000\253" # Uses: 348
"\377\377\377\377\377\377\377~" # Uses: 312
"\017\377\377\377\377\377\377\377" # Uses: 275
"\005\000\000\000" # Uses: 282
"\377\377\377\367" # Uses: 299
"\000\000\000\001" # Uses: 273
"\377\377\377\377\377\377\377\012" # Uses: 261
"\001\000\000\000\000\000\000\001" # Uses: 283
"\001\030" # Uses: 257
"UnknownFramePayload 5" # Uses: 270
"\377\377\377\377\377\377\377\030" # Uses: 245
"p\000\000\000\000\000\000\000" # Uses: 248
"\037\000\000\000\000\000\000\000" # Uses: 229
"\006UUUUUUU" # Uses: 239
"\000\000\000\000\000\000\000d" # Uses: 231
"\001s" # Uses: 233
"\001\000\000\000\000\000\000\026" # Uses: 233
"\377\377\377\377\377\377\377H" # Uses: 206
"\372\002\000\000" # Uses: 202
"\001\000\000\000\000\000\000\301" # Uses: 220
"\234\000\000\000\000\000\000\000" # Uses: 199
"\275\011" # Uses: 210
">\000" # Uses: 199
"\027\000" # Uses: 203
"\001\000\000\000\000\000\002X" # Uses: 158
"\006\030" # Uses: 191
"\015\000" # Uses: 167
")\000\000\000\000\000\000\000" # Uses: 113
"\363\014" # Uses: 103
"\377\377\003\362" # Uses: 125
"\001\000\000\000\000\000\000|" # Uses: 115
"E\000\000\000\000\000\000\000" # Uses: 92
"\221\000\000\000\000\000\000\000" # Uses: 89
"\377\377\377\377\377\377\014\371" # Uses: 89
"\000\000\000\000\000\000\000%" # Uses: 84
"7\000\000\000\000\000\000\000" # Uses: 88
"\000\000\000\000\000\000\000\354" # Uses: 62
"\025\001\000\000\000\000\000\000" # Uses: 67
"\000\000\000\026" # Uses: 40
"Y\001\000\000\000\000\000\000" # Uses: 48
"\006\000\000\000" # Uses: 50
"\036&" # Uses: 31
"\006\020\000\000" # Uses: 34
"\377\377\377|" # Uses: 20
"UnknownFramePayload 9" # Uses: 8
"\377\377\377\377\377\377\000\224" # Uses: 17
###### End of recommended dictionary. ######
Done 2743653 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.ttZNxw5bSL corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.UJm7yxk74J corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 121
```
#11882656	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113168 rss: 43Mb L: 458/2342 MS: 3 EraseBytes-ChangeBit-CopyPart-
#11903200	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113363 rss: 43Mb L: 453/2342 MS: 4 EraseBytes-InsertByte-EraseBytes-CopyPart-
#11972113	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 112944 rss: 43Mb L: 1696/2342 MS: 3 ChangeByte-CrossOver-EraseBytes-
#11983900	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113055 rss: 43Mb L: 69/2342 MS: 2 ChangeBit-EraseBytes-
#12092641	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113015 rss: 43Mb L: 197/2342 MS: 1 EraseBytes-
#12128323	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113348 rss: 43Mb L: 1681/2342 MS: 2 CrossOver-EraseBytes-
#12183519	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 112810 rss: 43Mb L: 2317/2317 MS: 1 EraseBytes-
#12222453	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113170 rss: 43Mb L: 1670/2317 MS: 4 InsertByte-ChangeBinInt-CopyPart-EraseBytes-
#12252760	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113451 rss: 43Mb L: 69/2317 MS: 2 EraseBytes-CopyPart-
#12264142	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113556 rss: 43Mb L: 199/2317 MS: 2 CopyPart-EraseBytes-
#12353003	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113330 rss: 43Mb L: 1043/2317 MS: 1 EraseBytes-
#12362501	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113417 rss: 43Mb L: 68/2317 MS: 3 ChangeBinInt-ChangeASCIIInt-EraseBytes-
#12390975	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113678 rss: 43Mb L: 192/2317 MS: 4 InsertByte-PersAutoDict-CopyPart-EraseBytes- DE: "\030\000\000\000"-
#12443219	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113120 rss: 43Mb L: 408/2317 MS: 4 EraseBytes-PersAutoDict-ShuffleBytes-CrossOver- DE: "\000\035"-
#12465960	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113326 rss: 43Mb L: 292/2317 MS: 1 EraseBytes-
#12653456	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113995 rss: 43Mb L: 67/2317 MS: 1 EraseBytes-
#12696277	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113359 rss: 43Mb L: 189/2317 MS: 1 EraseBytes-
#12986659	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113918 rss: 43Mb L: 444/2317 MS: 2 EraseBytes-InsertByte-
#13024037	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114245 rss: 43Mb L: 1649/2317 MS: 3 CrossOver-EraseBytes-ChangeByte-
#13173632	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114553 rss: 43Mb L: 176/2317 MS: 5 ChangeByte-InsertByte-ChangeBinInt-PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\000"-
#13271065	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114405 rss: 43Mb L: 174/2317 MS: 3 ShuffleBytes-CMP-EraseBytes- DE: "\001\000\000\004"-
#13299241	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114648 rss: 43Mb L: 133/2317 MS: 1 EraseBytes-
#13322219	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113865 rss: 43Mb L: 8/2317 MS: 3 InsertByte-EraseBytes-ChangeASCIIInt-
#13363145	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114214 rss: 43Mb L: 1634/2317 MS: 1 EraseBytes-
#13419696	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114698 rss: 43Mb L: 464/2317 MS: 1 EraseBytes-
#13549440	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 113860 rss: 43Mb L: 1390/2317 MS: 4 CopyPart-EraseBytes-PersAutoDict-CopyPart- DE: "\000\000\000\000\000\000\001\212"-
#13789857	REDUCE cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114915 rss: 43Mb L: 405/2317 MS: 2 InsertByte-EraseBytes-
#13797692	DONE   cov: 134 ft: 572 corp: 156/18Kb lim: 4096 exec/s: 114030 rss: 43Mb
###### Recommended dictionary. ######
"\000\000\000\000\000\000\000\024" # Uses: 27533
"\003\000" # Uses: 29488
"\377\377\377\377\377\377\377\005" # Uses: 27497
"}$\000\000\000\000\000\000" # Uses: 27618
"\000\000\000\000\000\000\000\002" # Uses: 27184
"\377\377\377\377" # Uses: 28823
"\005\000\000\000" # Uses: 29015
"\001\015" # Uses: 29398
"\000\035" # Uses: 29506
"\001\000\000\004" # Uses: 29021
"\377\035" # Uses: 29283
"\006\000\000\000\000\000\000\000" # Uses: 27482
"\016\000\000\000" # Uses: 28665
"\024\000" # Uses: 29157
"\001\000\000\000" # Uses: 28936
"\001\000\000\000\000\000\000\001" # Uses: 27140
"\030\000\000\000" # Uses: 28932
"\001\000\000\036" # Uses: 28822
"\000\000\000\000\000\000\000\000" # Uses: 27615
"\000\000\000\000\000\000\000\004" # Uses: 27567
"\377\377\377\377\377\377\377\377" # Uses: 27263
"\001\000\000\000\000\000\000\004" # Uses: 26943
"=\000" # Uses: 29037
"\341h\000\000\000\000\000\000" # Uses: 27135
"\007\000\000\000\000\000\000\000" # Uses: 27049
"\000\000\000\211" # Uses: 28441
"\377\377\377t" # Uses: 28679
"\001\000\0004" # Uses: 28195
"\000\000\000\000\000\000\001\212" # Uses: 26850
"\016\000\000\000\000\000\000\000" # Uses: 26779
"\012\000\000\000\000\000\000\000" # Uses: 26881
"\377\377\377\022" # Uses: 27618
"\377\032" # Uses: 28056
"\001\005" # Uses: 28040
"\037\000\000\000\000\000\000\000" # Uses: 26221
"\007\000" # Uses: 27203
"\000\000\000\000" # Uses: 25946
"\217\000\000\000\000\000\000\000" # Uses: 23640
"8\000\000\000" # Uses: 22302
"\002\000\000\000" # Uses: 21665
"\000:" # Uses: 18097
"\000\004" # Uses: 13786
"\010\000\000\000" # Uses: 13668
"\005\000" # Uses: 13357
"\006\000\000\000" # Uses: 11658
"\377\377\377\027" # Uses: 11247
"\001\000" # Uses: 10365
"\001\000\000C" # Uses: 9323
"\011\000\000\000\000\000\000\000" # Uses: 5833
###### End of recommended dictionary. ######
Done 13797692 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.UJm7yxk74J corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.1iarToVARm corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377(\344\334z\025H" # Uses: 362
"coenticate" # Uses: 344
"/\001" # Uses: 359
"\005\000\000\000\000\000\000\000" # Uses: 350
"\003\000\000\000" # Uses: 351
"\002\000\000\000\000\000\000\000" # Uses: 322
"\377\377\377\377\377\377\377k" # Uses: 310
"\001\000\000\025" # Uses: 326
"\202\377\377\377" # Uses: 314
"\370\377\377\377\377\377\377\177" # Uses: 279
"\377\377\377\377\377\377\377\003" # Uses: 281
"\377\377\377\377\377\377\377<" # Uses: 304
"pr`xauthenticate" # Uses: 286
"\377\377\377\377\377\377\377\007" # Uses: 299
"ating" # Uses: 311
"\006\000" # Uses: 274
"proxy-authenti" # Uses: 291
"\002\000" # Uses: 294
"ffffffffff" # Uses: 279
"tranenticate" # Uses: 299
"prethenticate" # Uses: 268
"2authenticate" # Uses: 262
"conteotcat" # Uses: 262
"\001\000\000\000\000\000\000\011" # Uses: 257
"\377\377\377\201" # Uses: 292
"\000\000\000\000\000\000\000," # Uses: 257
"\377\377\377\221" # Uses: 288
"\263\333\376\263" # Uses: 250
"prphntcatertransf" # Uses: 258
"tnont-" # Uses: 220
"\201\377\377\377" # Uses: 216
"\005\000\000\000" # Uses: 268
"\003\000\000\000\000\000\000\000" # Uses: 197
"ding" # Uses: 198
"\026\000\000\000" # Uses: 197
"cate" # Uses: 188
"\004UUUUUUU" # Uses: 186
"\000\004" # Uses: 169
"\377\377" # Uses: 197
"te" # Uses: 159
"\377\377\377\377\377\377\377\002" # Uses: 177
"\377\377\377\377\377\377\377\001" # Uses: 194
"\000\000\000\003" # Uses: 158
"\015\374\225a" # Uses: 152
"co" # Uses: 170
"conntgkate" # Uses: 170
"xroxhayun-tetipppppppppppppppppppa" # Uses: 154
"contejt" # Uses: 160
"\377\377\377\002" # Uses: 145
"\377\033" # Uses: 133
"proxy-authenticatn" # Uses: 118
"\000\000\000\000\000\000\000\005" # Uses: 143
"\000\000\000\000\000\000\000n" # Uses: 132
"of" # Uses: 105
"v\000\000\000\000\000\000\000" # Uses: 133
"-authenticate" # Uses: 107
"conntgcate" # Uses: 107
"reqt-length" # Uses: 98
"\377\377\377\005" # Uses: 82
"content" # Uses: 82
"\010\000" # Uses: 75
"\232\376\377\377" # Uses: 64
"\005\377\177\377" # Uses: 66
"conntfffff" # Uses: 82
"\255\003\000\000\000\000\000\000" # Uses: 43
"\216\376\377\377" # Uses: 40
"#o" # Uses: 38
"\214\377\377\377" # Uses: 35
"ao" # Uses: 26
"cc" # Uses: 27
"\377\377\377\377\377\377\002\313" # Uses: 17
"cono" # Uses: 25
"ofc" # Uses: 27
"\001\000\000\000\000\000\000\035" # Uses: 21
"ta" # Uses: 10
"\001\000\000\000\000\000\000\022" # Uses: 17
"dier" # Uses: 11
"TUUUUUU\005" # Uses: 4
###### End of recommended dictionary. ######
Done 1185520 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.1iarToVARm corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.qFO2epbDw1 corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 122
```
"\253\252\252\252\252\252\252\002" # Uses: 1557
"htt\377\377\377\377\377\377\377\377\377\377\377\201\201\201\201\201\201\201\201\377\377\377\377\377\377\377\377\377\377\377\377\377f/o\377b_Hr?k\233\206=\344\366k\233\206=\344\366\374" # Uses: 1334
"\001\000\000\026" # Uses: 1524
"?key=\344\366\374" # Uses: 1485
"\000\000\000\000\000\000\000\010" # Uses: 1445
"\377\377\377\377\377\377\377?" # Uses: 1413
"5\001\000\000" # Uses: 1480
"Wk" # Uses: 1477
"http://foo/ba//foo/bar?key=\344r?key=\344\366\374" # Uses: 1300
"\310\000" # Uses: 1422
"http://foo/bar?key=\344\366\374" # Uses: 1308
"onteneL-ng1" # Uses: 1371
"-\001" # Uses: 1314
"\001;\266\357" # Uses: 1248
"\007\320" # Uses: 1332
"\001\000\000\000\000\000\000\010" # Uses: 1260
"13" # Uses: 1327
"! 1" # Uses: 1283
"\252\252\252\252\252\252\252\002" # Uses: 1233
"&\003\000\000\000\000\000\000" # Uses: 1176
"\377\377\377\377\377\377\000$" # Uses: 1210
"3\001\000\000" # Uses: 1175
"\011\000\000\000\000\000\000\000" # Uses: 1130
"\377\377\377\225" # Uses: 1065
"tt/1h\376\377\377ocation: htt/1\376\377\377\377.1 301 Moved" # Uses: 991
"\015\000\000\000\000\000\000\000" # Uses: 989
"\000\000\000\000\000\000\000\004" # Uses: 998
"0nteneL-ng1" # Uses: 986
"htt/1\376\377\377\377.1 301 Moved" # Uses: 921
"2227   TTP/4.1 \242ed" # Uses: 932
"G\022\3758" # Uses: 979
"-nes5\035" # Uses: 909
"\244\000\000\000\000\000\000\000" # Uses: 915
"HTT" # Uses: 943
": 1" # Uses: 906
"\377\377\377\377\377\377\377\007" # Uses: 935
"-0" # Uses: 882
"\377\377\377\377\377\377\007]" # Uses: 913
"\001\003\372\360" # Uses: 856
"ht\344\366\374" # Uses: 825
"2226   TTP/4.1 \242ed" # Uses: 783
"\001\000\000\002" # Uses: 812
"k\011\011\011\011kye: a" # Uses: 768
"1 Mnd" # Uses: 803
"ook" # Uses: 716
"?key=\344\362\374" # Uses: 651
"\377\377\377\307" # Uses: 708
"\000\000" # Uses: 673
"2 2" # Uses: 602
"4(b" # Uses: 633
"htu/2\376\377\377\377.1 301 Moved" # Uses: 536
"1 Moved" # Uses: 589
"1(b" # Uses: 591
"\377\377\377\377\377\377\377\271" # Uses: 562
"Sr?keq=\344\326\374" # Uses: 507
"\233\213\213\3201\376\377\377\377.1 301 Moved" # Uses: 532
"nd" # Uses: 465
"-055-" # Uses: 414
"14" # Uses: 436
"\000-" # Uses: 441
"1 301" # Uses: 395
"\377\377\377\377\377\377\012\013" # Uses: 349
"-0000" # Uses: 341
"w\027" # Uses: 370
"\3775\033\257" # Uses: 341
"'\274\206\252" # Uses: 271
"8CQ 2" # Uses: 305
"\014:\001\333" # Uses: 319
"1.on:" # Uses: 265
"\377\377\377\377\377\377\377g" # Uses: 233
"\002\372" # Uses: 237
"\377\377\377\377\377\377\377\012" # Uses: 196
"5\001" # Uses: 215
"\265tan" # Uses: 215
"bar?key\306\344\366\375" # Uses: 147
"-110-" # Uses: 124
"2(b" # Uses: 110
"-0000000\316\316\313\304" # Uses: 26
###### End of recommended dictionary. ######
Done 2806885 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.qFO2epbDw1 corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.SqEs0KFCJG corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\377" # Uses: 1313
"\017\000\000\000\000\000\000\000" # Uses: 1337
"\317\364fu" # Uses: 1278
"_+ev" # Uses: 1266
"\001\000\000\000" # Uses: 1253
"]\000\000\000\000\000\000\000" # Uses: 1266
"-#ength: 2" # Uses: 1261
"S\000\000\000\000\000\000\000" # Uses: 1261
"VUUUUUU\005" # Uses: 1091
"\001\000\000\000\000\000\000\003" # Uses: 1145
"+99u`" # Uses: 1125
"\001\000\000\010" # Uses: 1068
"\377\377\377\377\377\377\377\253" # Uses: 1090
"15ue" # Uses: 1108
"\375\377\377\377" # Uses: 1048
"Lzc\202" # Uses: 1048
"J\000\000\000\000\000\000\000" # Uses: 1052
"\233\377\377\377" # Uses: 991
"&uJ\325" # Uses: 1011
"\001\000\000\001" # Uses: 972
"00ue" # Uses: 933
"0\215" # Uses: 996
"\000\000\000\005" # Uses: 957
"\001\000\000\000\000\000\000\005" # Uses: 941
"eT" # Uses: 979
"\324\345JJ" # Uses: 947
"\010\000\000\000\000\000\000\000" # Uses: 936
"\253\252\252\252\252\252\252\012" # Uses: 915
"1\337K\371" # Uses: 916
"\001\000\000\000\000\000\001\027" # Uses: 850
"2\003" # Uses: 906
"\377\377\377\003" # Uses: 919
"(+\215\221" # Uses: 856
"\377\377\377\377\377\377\377\315" # Uses: 870
"\377\377" # Uses: 839
"\377\020" # Uses: 839
"2\321b\350" # Uses: 831
"\377\377\377\377\377\377\377\017" # Uses: 801
"\377\377\377\377\377\377\377\262" # Uses: 801
"\026\3015T" # Uses: 714
"\023\233@\224" # Uses: 697
"HTTP/1.\313\337\315\3170 OK" # Uses: 680
"j\034\210D" # Uses: 625
"\377\377\377\377\377\377\377\020" # Uses: 590
"!\003\000\000\000\000\000\000" # Uses: 643
"04" # Uses: 614
"\266\364\225l" # Uses: 583
"s\000\000\000\000\000\000\000" # Uses: 558
"\216\376\377\377" # Uses: 542
"H\000\000\000\000\000\000\000" # Uses: 519
"\327.m\300" # Uses: 545
"-Length: 2" # Uses: 509
"\362\357p\203" # Uses: 527
"\003\000" # Uses: 512
"\376\377\377\234" # Uses: 442
"\010\000\000\000" # Uses: 411
"\001\000\000\000\000\000\000\021" # Uses: 440
"+99u\340" # Uses: 405
"\000\000\000\000\000\000\004}" # Uses: 404
"\311J^(" # Uses: 381
"0\377\377r-Encodhng: c20\330 OK" # Uses: 357
"\001\000\000\006" # Uses: 315
"\011\000" # Uses: 308
"V\316^\264" # Uses: 293
"\007\000\000\000" # Uses: 293
"\220\037\000\000" # Uses: 285
"\000\000" # Uses: 256
"40000000000000000h:0000000" # Uses: 233
"\000\000\000\000\000\000\000\002" # Uses: 228
"\005\000\000\000\000\000\000\000" # Uses: 198
"3\3364K" # Uses: 196
"\376\377\376\233" # Uses: 197
"\026\213\263\317" # Uses: 179
"\377\377\376\277" # Uses: 144
"\001\000\000\003" # Uses: 158
"/1.1xEncodhng: c200 OK" # Uses: 71
"xt" # Uses: 81
"\377\005" # Uses: 10
###### End of recommended dictionary. ######
Done 1796659 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.SqEs0KFCJG corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.5UKzNZFDH1 corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 121
```
"\341\377\377\377" # Uses: 40848
"\001\000\000\000\000\000\000\000" # Uses: 40738
"\377\377\377\377\377\377\377\016" # Uses: 40399
"\376\377\377\377\377\377\377\377" # Uses: 40541
"\377\377\377\377\377\377\377-" # Uses: 39734
"\000\000\000\374" # Uses: 40859
"\032\000\000\000\000\000\000\000" # Uses: 40571
"\001\000\000\000\000\000\000\001" # Uses: 40052
"\233\227romium.org" # Uses: 38689
"\227\227\215\220mium.org" # Uses: 38700
"\311\377\377\377" # Uses: 40697
"\377\377\377\373" # Uses: 40204
"chmoriul.org" # Uses: 38904
"chr=mium.org" # Uses: 38566
"chmorium.org" # Uses: 38655
"\377\377\377\377\377\377\377\007" # Uses: 39755
"chro\223\226\212\217.org" # Uses: 38526
"\014\000\000\000\000\000\000\000" # Uses: 39609
"\001\000\000\010" # Uses: 40192
"\000\000\000\000\000\000\000\001" # Uses: 39556
"\005\000\000\000\000\000\000\000" # Uses: 39356
"\000\000\000\000\000\000\000\006" # Uses: 39593
"\000\005" # Uses: 39639
"R\000\000\000\000\000\000\000" # Uses: 39242
"\000\000\000\000\000\000\000\016" # Uses: 38935
"\000\000\000\000\000\000\000\306" # Uses: 39339
"\001\000\000*" # Uses: 39258
"\000\000\000\225" # Uses: 38419
"chromium.org" # Uses: 37411
"\264\377\377\377" # Uses: 38725
"\223\377\377\377" # Uses: 38931
"\004\000\000\000\000\000\000\000" # Uses: 38331
"n\000\000\000" # Uses: 37971
"\011\000" # Uses: 38402
"\013\000\000\000\000\000\000\000" # Uses: 37913
"\001\000\000\005" # Uses: 37609
" \001H`H`\000\000\000\000\000\000\000\000\210\210" # Uses: 35241
"\000\000\000q" # Uses: 37668
"chromium.or\225" # Uses: 36101
"bar" # Uses: 37449
"\000\000\000\000\000\000?\\" # Uses: 36928
"foo" # Uses: 37454
"f]o" # Uses: 37018
"\000\000\000\000\000\000\000\020" # Uses: 36817
"\000\000\000\000\000\000\000\004" # Uses: 37082
"\377\377\377\306" # Uses: 37470
"\030\000" # Uses: 36861
"\001\000\000\001" # Uses: 37002
"I\000\000\000\000\000\000\000" # Uses: 36836
"chr\000mium.org" # Uses: 35564
"jello" # Uses: 36934
"\377\377\377Q" # Uses: 36612
"fo\000" # Uses: 36578
"\377\377\377\377\377\377\377\376" # Uses: 36469
"\350\377\377\377" # Uses: 36674
" \001H`Hh\000\000\000\000\000\000\000\000\210\210" # Uses: 34288
"\001\000\000\022" # Uses: 36310
"\365\377\377\377" # Uses: 36267
"\000\031" # Uses: 36437
"chromium.orp" # Uses: 34644
"\001\000\000\000\000\000\000 " # Uses: 36147
"6\000\000\000" # Uses: 34801
" \000\000\000\000\000\000\000" # Uses: 34073
"hello" # Uses: 33284
"\367\010\010\010" # Uses: 32205
"\314\377\377\377" # Uses: 31969
"aoo" # Uses: 31486
"\010\010\012\010" # Uses: 30055
"\001\000\000\004" # Uses: 26452
"\377\377\377\371" # Uses: 26064
"\377\377\377\377\377\377\377\000" # Uses: 25739
"\000\000\000\020" # Uses: 23276
"\377\003" # Uses: 21126
"\000\002" # Uses: 20561
"\0002" # Uses: 12875
"\376\377\377\377" # Uses: 12058
"\376\377\377\367" # Uses: 4458
"\000\000\000\004" # Uses: 2490
###### End of recommended dictionary. ######
Done 41355948 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.5UKzNZFDH1 corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.j07QBeyuFs corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 122
```
"S#equeonte" # Uses: 1901
"Vesion" # Uses: 1934
"NotAyfetp" # Uses: 1881
"\377\377\377\377\377\377\377\015" # Uses: 1876
"3\000\000\000" # Uses: 1983
"\014\000\000\000\000\000\000\000" # Uses: 1960
"V.armion" # Uses: 1848
"V.ers,io" # Uses: 1809
"\377\377\377\377\377\377\377\012" # Uses: 1915
";\000\000\000" # Uses: 1945
"%\000\000\000\000\000\000\000" # Uses: 1803
"\001\001" # Uses: 1809
"uSqene\357\277\275\357" # Uses: 1821
"\001\000\000\000\000\000\000&" # Uses: 1790
"uSqenegeV.ersion" # Uses: 1648
"Sequeonten" # Uses: 1707
"Ct" # Uses: 1932
"\377\377\377'" # Uses: 1858
"\377\377\241\226" # Uses: 1856
"\004\000\000\000\000\000\000\000" # Uses: 1773
"NotAyfet" # Uses: 1789
"\001\000\000\000\000\000\000\250" # Uses: 1698
"ContentTon6" # Uses: 1559
"\001\000\000\306" # Uses: 1778
"\377\377\000\000" # Uses: 1792
"\377\377\377W" # Uses: 1743
"NotAyfetpe" # Uses: 1486
"Conten" # Uses: 1682
"Bs" # Uses: 1692
"me{sag" # Uses: 1605
"V#equeon\357\277\275\357\277\275\357\277\275\357" # Uses: 1424
"Vh" # Uses: 1689
"SntentTon6" # Uses: 1487
"7\000\000\000\000\000\000\000" # Uses: 1526
"\000\000\000\000\000\000\000\016" # Uses: 1562
"1\000\000\000\000\000\000\000" # Uses: 1483
"S\357\277\275\357\277\275\357\277\275" # Uses: 1399
"\000\000\000\000\000\000\000\003" # Uses: 1373
"\355\377\377\377" # Uses: 1453
"CtTyp;" # Uses: 1407
"Sete" # Uses: 1439
"\001\000\001\362" # Uses: 1475
"NotAyfe" # Uses: 1389
"S\357\277\275\357\277\275\357" # Uses: 1281
"\001\000\000\215" # Uses: 1349
"m\374\000\000" # Uses: 1306
"Sece,73," # Uses: 1260
"NotAencTyp" # Uses: 1240
"\377\377\377\377\377\377\377\014" # Uses: 1267
"\001\000\000\000\000\000\000\245" # Uses: 1186
"\030\000\000\000\000\000\000\000" # Uses: 1219
"Bequence" # Uses: 1159
"V.ersio=" # Uses: 1099
"Be" # Uses: 1216
"Not\357\277\275\357\277\275" # Uses: 1067
"o\205\002\000\000\000\000\000" # Uses: 1129
"\377\377\377\020" # Uses: 1111
"V.ermion" # Uses: 1022
"V.ersi7on\357" # Uses: 998
"eq" # Uses: 1122
"o.Versin" # Uses: 1016
"V\357\277\275armion" # Uses: 874
"Noquence" # Uses: 928
"\377\377\377\377\377\377\3777" # Uses: 809
"Seuoeetqnn" # Uses: 709
"Nn" # Uses: 784
"\000\007/\225" # Uses: 732
"V.etpe" # Uses: 663
"\014\314\314\314" # Uses: 681
"\377\255" # Uses: 706
"V.ersiy" # Uses: 641
"V.ersi" # Uses: 493
"\377\377\377\377\377\377\377\000" # Uses: 430
"V.e" # Uses: 371
"\235\000\000\000\000\000\000\000" # Uses: 289
"\357\277\275\357\277\2752\357\277\275" # Uses: 190
"Vr" # Uses: 125
"\004\000\000\000" # Uses: 32
###### End of recommended dictionary. ######
Done 5480101 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.j07QBeyuFs corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.gybg2eCV0Y corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#1782801	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31277 rss: 42Mb L: 267/1600 MS: 2 CrossOver-EraseBytes-
#1804139	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31651 rss: 42Mb L: 285/1600 MS: 3 CrossOver-ChangeBinInt-PersAutoDict- DE: "A\001\000\000\000\000\000\000"-
#1820258	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31383 rss: 42Mb L: 264/1600 MS: 4 EraseBytes-ShuffleBytes-ChangeBit-CrossOver-
#1826959	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31499 rss: 42Mb L: 260/1600 MS: 1 EraseBytes-
#1837580	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31682 rss: 42Mb L: 258/1600 MS: 1 EraseBytes-
#1907814	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31275 rss: 42Mb L: 258/1600 MS: 3 ShuffleBytes-InsertRepeatedBytes-EraseBytes-
#1925500	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31565 rss: 42Mb L: 257/1600 MS: 1 EraseBytes-
#2060676	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31702 rss: 42Mb L: 256/1600 MS: 1 EraseBytes-
#2097152	pulse  cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31775 rss: 42Mb
#2254701	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31756 rss: 42Mb L: 284/1600 MS: 5 CrossOver-ChangeBit-CopyPart-EraseBytes-ChangeByte-
#2261317	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31849 rss: 42Mb L: 283/1600 MS: 1 EraseBytes-
#2265517	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31908 rss: 42Mb L: 208/1600 MS: 5 CrossOver-ShuffleBytes-InsertByte-CMP-EraseBytes- DE: "\377\377\377\377"-
#2270178	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31530 rss: 42Mb L: 199/1600 MS: 1 EraseBytes-
#2279604	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31661 rss: 42Mb L: 198/1600 MS: 1 EraseBytes-
#2297969	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31916 rss: 42Mb L: 197/1600 MS: 5 ChangeBinInt-CopyPart-ChangeBit-InsertByte-EraseBytes-
#2298211	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31919 rss: 42Mb L: 127/1600 MS: 2 EraseBytes-CrossOver-
#2299552	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31938 rss: 42Mb L: 108/1600 MS: 1 EraseBytes-
#2299826	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31942 rss: 42Mb L: 194/1600 MS: 4 ShuffleBytes-CrossOver-ShuffleBytes-EraseBytes-
#2300372	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31511 rss: 42Mb L: 101/1600 MS: 1 EraseBytes-
#2316593	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31734 rss: 42Mb L: 97/1600 MS: 1 EraseBytes-
#2328114	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31891 rss: 42Mb L: 193/1600 MS: 1 EraseBytes-
#2516983	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31860 rss: 42Mb L: 172/1600 MS: 4 InsertByte-EraseBytes-CrossOver-ChangeBit-
#2519388	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31890 rss: 42Mb L: 162/1600 MS: 5 CrossOver-ShuffleBytes-ChangeASCIIInt-ChangeBit-EraseBytes-
#2710103	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31883 rss: 42Mb L: 161/1600 MS: 5 CMP-InsertRepeatedBytes-EraseBytes-ChangeBinInt-CopyPart- DE: "\001\000\000\000\000\000\000\001"-
#3101299	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31972 rss: 42Mb L: 1541/1600 MS: 1 EraseBytes-
#3165963	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31979 rss: 42Mb L: 256/1600 MS: 4 CopyPart-ChangeByte-PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\001\000"-
#3591174	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 32064 rss: 42Mb L: 156/1600 MS: 1 EraseBytes-
#3594162	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 32090 rss: 42Mb L: 152/1600 MS: 3 ChangeByte-PersAutoDict-EraseBytes- DE: "\001\000"-
#3595449	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 32102 rss: 42Mb L: 143/1600 MS: 2 CMP-EraseBytes- DE: "\010\340\377\377\037\000\000\000"-
#3600417	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 32146 rss: 42Mb L: 130/1600 MS: 3 ChangeBinInt-CrossOver-EraseBytes-
#3735102	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31923 rss: 42Mb L: 129/1600 MS: 5 ChangeBinInt-EraseBytes-InsertByte-ChangeBit-InsertByte-
#3795155	REDUCE cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 32162 rss: 42Mb L: 1538/1600 MS: 3 PersAutoDict-ShuffleBytes-EraseBytes- DE: "\377\377\377\377\377\377\377\377"-
#3864025	DONE   cov: 187 ft: 588 corp: 99/20Kb lim: 4096 exec/s: 31934 rss: 42Mb
###### Recommended dictionary. ######
"\007\000\000\000\000\000\000\000" # Uses: 8374
"\027\000\000\000\000\000\000\000" # Uses: 8453
"\377\377\377\377\036\377\377\300" # Uses: 8560
"\377\377" # Uses: 8517
"\377\377\377\377\377\377\377\000" # Uses: 8583
"\001\000" # Uses: 8599
"\004\000\200\000\000\000\000\000" # Uses: 8709
"\020\000\000\000\000\000\000\000" # Uses: 8510
"\007\000\000\000" # Uses: 8524
"tneG" # Uses: 8398
"\000\000" # Uses: 8646
"\000\010" # Uses: 8461
"\377\377\377\377\377\377\377\003" # Uses: 8383
"\001\000\000\000\000\000\001\000" # Uses: 8490
"\000\000\000\000\000\000\000\001" # Uses: 8557
"\377\377\377\377" # Uses: 8499
"\377\377\377\377\377\377\377\007" # Uses: 8620
"\000\000\000\000\000\000\000\005" # Uses: 8485
"\006UUUUUUV" # Uses: 8514
"\003\000" # Uses: 8473
"\000\000\000\000" # Uses: 8412
"\023\000\000\000\000\000\000\000" # Uses: 8545
"uneG" # Uses: 8433
"\003\000\000\000" # Uses: 8589
"\377\377\377\377\377\377\377\377" # Uses: 8561
"\001\000\000\000\000\000\000\004" # Uses: 8360
"\001\000\000\000" # Uses: 8491
"\000\000\000\000\000\000\000\346" # Uses: 8502
"\010\000\000\000\000\000\000\000" # Uses: 8385
"TUUUUUU\005" # Uses: 8571
"\377\377\377\377\377\377\377\001" # Uses: 8330
"\252\252\252\252\252\252\252\012" # Uses: 8242
"\000\000\000\000\000\000\000\007" # Uses: 8367
"\000\000\000\000\000\000\000\000" # Uses: 8217
"\015\000" # Uses: 8173
"A\001\000\000\000\000\000\000" # Uses: 8023
"\030\000\000\000\000\000\000\000" # Uses: 8141
"\000\000\000\000\000\000\000\037" # Uses: 8037
"\036\000\000\000\000\000\000\000" # Uses: 7441
"\000\000\000\031" # Uses: 6975
"\\\000\000\000\000\000\000\000" # Uses: 5173
"7\000\000\000\000\000\000\000" # Uses: 4915
"\001\000\000\000\000\000\000\001" # Uses: 2396
"\010\340\377\377\037\000\000\000" # Uses: 551
###### End of recommended dictionary. ######
Done 3864025 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.gybg2eCV0Y corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.UYTY01U5In corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 122
```
#4622351	REDUCE cov: 435 ft: 692 corp: 135/15881b lim: 4096 exec/s: 44022 rss: 42Mb L: 480/3903 MS: 1 EraseBytes-
#4626657	REDUCE cov: 435 ft: 692 corp: 135/15879b lim: 4096 exec/s: 44063 rss: 42Mb L: 69/3903 MS: 1 EraseBytes-
#4664428	REDUCE cov: 435 ft: 692 corp: 135/15878b lim: 4096 exec/s: 44004 rss: 42Mb L: 68/3903 MS: 1 EraseBytes-
#4707075	REDUCE cov: 435 ft: 692 corp: 135/15839b lim: 4096 exec/s: 43991 rss: 42Mb L: 848/3903 MS: 2 CopyPart-EraseBytes-
#4722301	REDUCE cov: 435 ft: 692 corp: 135/15792b lim: 4096 exec/s: 43725 rss: 42Mb L: 433/3903 MS: 1 EraseBytes-
#4725627	REDUCE cov: 435 ft: 692 corp: 135/15785b lim: 4096 exec/s: 43755 rss: 42Mb L: 426/3903 MS: 1 EraseBytes-
#4747654	REDUCE cov: 435 ft: 692 corp: 135/15765b lim: 4096 exec/s: 43959 rss: 42Mb L: 206/3903 MS: 2 EraseBytes-CopyPart-
#4761980	REDUCE cov: 435 ft: 692 corp: 135/15721b lim: 4096 exec/s: 43687 rss: 42Mb L: 804/3903 MS: 1 EraseBytes-
#4773922	REDUCE cov: 435 ft: 692 corp: 135/15704b lim: 4096 exec/s: 43797 rss: 42Mb L: 409/3903 MS: 2 CrossOver-EraseBytes-
#4798829	REDUCE cov: 435 ft: 692 corp: 135/15703b lim: 4096 exec/s: 43625 rss: 42Mb L: 139/3903 MS: 2 ChangeBit-EraseBytes-
#4810776	REDUCE cov: 435 ft: 692 corp: 135/15700b lim: 4096 exec/s: 43734 rss: 42Mb L: 628/3903 MS: 2 PersAutoDict-EraseBytes- DE: "\377\377\377\003"-
#4823805	REDUCE cov: 435 ft: 692 corp: 135/15699b lim: 4096 exec/s: 43852 rss: 42Mb L: 64/3903 MS: 4 PersAutoDict-CMP-ChangeBinInt-EraseBytes- DE: "\377\001"-"1M0K\006\012+\006\001\004\001\202\332K/\001\014=72057594037927829.560991448334248.268435455"-
#4860273	REDUCE cov: 435 ft: 692 corp: 135/15697b lim: 4096 exec/s: 43786 rss: 42Mb L: 77/3903 MS: 3 EraseBytes-ChangeBinInt-CopyPart-
#4870783	REDUCE cov: 435 ft: 692 corp: 135/15684b lim: 4096 exec/s: 43489 rss: 42Mb L: 646/3903 MS: 5 ShuffleBytes-ChangeBit-EraseBytes-InsertByte-CrossOver-
#4907404	REDUCE cov: 435 ft: 692 corp: 135/15680b lim: 4096 exec/s: 43816 rss: 42Mb L: 135/3903 MS: 1 EraseBytes-
#4928065	REDUCE cov: 435 ft: 692 corp: 135/15679b lim: 4096 exec/s: 43611 rss: 42Mb L: 55/3903 MS: 1 EraseBytes-
#4951781	REDUCE cov: 435 ft: 692 corp: 135/15678b lim: 4096 exec/s: 43436 rss: 42Mb L: 50/3903 MS: 1 EraseBytes-
#4969408	REDUCE cov: 435 ft: 692 corp: 135/15677b lim: 4096 exec/s: 43591 rss: 42Mb L: 67/3903 MS: 2 ChangeBinInt-EraseBytes-
#4984865	REDUCE cov: 435 ft: 692 corp: 135/15665b lim: 4096 exec/s: 43726 rss: 42Mb L: 399/3903 MS: 2 EraseBytes-InsertByte-
#4990541	REDUCE cov: 435 ft: 692 corp: 135/15660b lim: 4096 exec/s: 43776 rss: 42Mb L: 148/3903 MS: 1 EraseBytes-
#5004273	REDUCE cov: 435 ft: 692 corp: 135/15620b lim: 4096 exec/s: 43515 rss: 42Mb L: 359/3903 MS: 2 CopyPart-EraseBytes-
#5063249	REDUCE cov: 435 ft: 692 corp: 135/15618b lim: 4096 exec/s: 43648 rss: 42Mb L: 94/3903 MS: 1 EraseBytes-
#5065859	REDUCE cov: 435 ft: 692 corp: 135/15616b lim: 4096 exec/s: 43671 rss: 42Mb L: 75/3903 MS: 5 ChangeBit-ChangeByte-PersAutoDict-EraseBytes-CopyPart- DE: "\001\003"-
#5139020	REDUCE cov: 435 ft: 692 corp: 135/15605b lim: 4096 exec/s: 43551 rss: 42Mb L: 351/3903 MS: 1 EraseBytes-
#5233055	DONE   cov: 435 ft: 692 corp: 135/15605b lim: 4096 exec/s: 43248 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\025" # Uses: 12143
"\000\000\000\200" # Uses: 12868
"\000\000\000\020" # Uses: 13016
"\002\000\000\000\000\000\000\000" # Uses: 12521
"\001\000\000\000" # Uses: 13184
"\201\000\000\000" # Uses: 12708
"\010\000\000\000\000\000\000\000" # Uses: 12309
"\015\000" # Uses: 13169
"\377\377\377\377\377\377\377\013" # Uses: 12187
"\377\001" # Uses: 12895
"47888465813" # Uses: 11426
"\177\000" # Uses: 12921
"\377\020" # Uses: 13116
"\000\000\000\002" # Uses: 12838
"\377\377\377\377\377\377\000l" # Uses: 12207
"*\002\000\000\000\000\000\000" # Uses: 11854
"0.0.0.2" # Uses: 11942
"(\000\000\000\000\000\000\000" # Uses: 11947
"\377\177" # Uses: 12677
"\377\377\377\377\377\005\373\351" # Uses: 11924
"\332K/\001\014D562949953421200.127.0.562949953421184.0.0.5.127.64.7205539" # Uses: 8221
"\335\000\000\000\000\000\000\000" # Uses: 11601
"\200\000" # Uses: 12357
"\377\377\377\003" # Uses: 11951
"\0051158" # Uses: 11500
"\007\036" # Uses: 11966
"\000\001\000\000\000\000\000\000" # Uses: 10977
"16374.118.255.4.118.118.1" # Uses: 8979
"\000\000\000\000" # Uses: 10642
"\001\000\000\000\000\000\000\000" # Uses: 9554
".\005\000\000\000\000\000\000" # Uses: 9564
"\377\003" # Uses: 10142
"\001\003" # Uses: 9429
"\002\244" # Uses: 8873
"268435329.34359738261.72057594037927935.72057594037927866.45.21" # Uses: 5536
"h\000\000\000\000\000\000\000" # Uses: 7216
"\001\030" # Uses: 6059
"\344\000\000\000\000\000\000\000" # Uses: 5700
"\001\000\000\000\000\000\001)" # Uses: 4530
"0.2.71.8.0.0.0.11904.0.0.0.0.0.0.0.15488.0.4" # Uses: 3321
"\330\000" # Uses: 4183
"16313.50.50.51.51.55.50.48.51.54.56.53.52.55.55.53.56.48.2097079" # Uses: 2450
"G\000\000\000" # Uses: 3378
"31.0.1.64.16.0.0.121.0.0.0.0.0.0.0.17.0" # Uses: 2239
"108.108.108.108.108.108.108.108.108.108.108.108.108.108.108.108." # Uses: 2014
"\274\010\000\000\000\000\000\000" # Uses: 2541
"\000D" # Uses: 2559
"\224\007\000\000\000\000\000\000" # Uses: 2365
"\232\000" # Uses: 2191
"\235\000\000\000\000\000\000\000" # Uses: 1627
"\000\000\000\000\000\000\000\000" # Uses: 1050
"1M0K\006\012+\006\001\004\001\202\332K/\001\014=72057594037927829.560991448334248.268435455" # Uses: 513
###### End of recommended dictionary. ######
Done 5233055 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.UYTY01U5In corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.FDNXmCWrVk corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"U*\010" # Uses: 26769
"\003\000\000\200" # Uses: 26363
"\030\000" # Uses: 26421
"\177\000\000\007" # Uses: 26397
"U\004\006" # Uses: 26519
"\312\377\377\377" # Uses: 26240
"\200\000" # Uses: 26162
"\002\000\000\000\000\000\000\000" # Uses: 25973
"Y\000\000\000\000\000\000\000" # Uses: 25791
"/\004\006" # Uses: 25929
"U\006h" # Uses: 25798
"[\004\006" # Uses: 25958
"\001\000\000\000\000\000\000w" # Uses: 25683
"\001\000\000\006" # Uses: 25615
"Y\004\006" # Uses: 25506
"\004\000\000@" # Uses: 25569
"d\004\006" # Uses: 25299
"\033\000\000@" # Uses: 25398
"\241\000\000\003" # Uses: 24807
"\011\006\006" # Uses: 24785
"\201\000\000\007" # Uses: 24667
"\003\000\000\000\000\000\000\000" # Uses: 24474
"z." # Uses: 24421
"\001\000" # Uses: 24204
"\032\000\000@" # Uses: 24164
"\300\000\000\033" # Uses: 24297
" \000\000\025" # Uses: 23948
"\227\000\000\000\000\000\000\000" # Uses: 23433
"j?" # Uses: 23806
"\020\000\000\000" # Uses: 23996
"\200\000\000\005" # Uses: 23964
"_\004\006" # Uses: 23608
"\201\000\000\020" # Uses: 23268
"oo$ooo" # Uses: 23280
"U\0040" # Uses: 23354
"\377\377\377\177" # Uses: 22886
"\000\000\000\000\000\000\000k" # Uses: 22664
"!\000\000\020" # Uses: 22545
"\001\000\000\021" # Uses: 22409
"ooooooofoo" # Uses: 22188
"\022\000\000\000" # Uses: 22334
"\000\000\000\021" # Uses: 22298
"\037\000\000\000\000\000\000\000" # Uses: 21750
"\375\320" # Uses: 22025
"U\006\006" # Uses: 21869
"\377\377\377\005" # Uses: 21853
" \000\000\020" # Uses: 21506
"\200\000\000\010" # Uses: 21718
"\024\000\000\000\000\000\000\000" # Uses: 20589
" \000\000\010" # Uses: 20406
"j?\006" # Uses: 19826
"\032\000\000\300" # Uses: 19738
"\010\000\000\000" # Uses: 19786
"\012\000\000@" # Uses: 19479
"\231\000\000\000\000\000\000\000" # Uses: 19044
"\325]" # Uses: 18464
"\277\000\000\013" # Uses: 17399
"U\004(" # Uses: 16789
"\016\000\000@" # Uses: 15805
"\000\000\000\000\000\000\000\332" # Uses: 13730
"\000\000\000\200" # Uses: 13871
"\031\000\000@" # Uses: 12848
"U\004*" # Uses: 11585
"ooo*Ooofoo" # Uses: 11223
"oooooofoo" # Uses: 8263
"\201\000\000\001" # Uses: 7358
"\200\000\000\013" # Uses: 7032
"*\000\000\000\000\000\000\000" # Uses: 7084
"\"\001\000\000\000\000\000\000" # Uses: 7220
"\000\000\000\000\000\000\000b" # Uses: 7125
"\377\377\377\377\377\377\377\036" # Uses: 6728
"\001\000\000\000\000\000\000\025" # Uses: 6320
"\377\377\377\001" # Uses: 6035
"\377\377" # Uses: 5880
"\001\000\000\000\000\000\000\001" # Uses: 4280
"\377\377\377\017" # Uses: 4455
"\240\000\000\000" # Uses: 4439
"\033\000" # Uses: 3630
###### End of recommended dictionary. ######
Done 38619869 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.FDNXmCWrVk corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.QJzTvU6FRn corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#32728052	NEW    cov: 678 ft: 1697 corp: 514/69Kb lim: 4580 exec/s: 300257 rss: 43Mb L: 203/2084 MS: 2 PersAutoDict-ChangeBit- DE: "\013\000\000\000\000\000\000\000"-
#33147163	NEW    cov: 678 ft: 1698 corp: 515/69Kb lim: 4580 exec/s: 298623 rss: 43Mb L: 124/2084 MS: 1 CopyPart-
#33295400	REDUCE cov: 678 ft: 1698 corp: 515/69Kb lim: 4580 exec/s: 299958 rss: 43Mb L: 232/2084 MS: 2 PersAutoDict-EraseBytes- DE: "\321\000\000\000\000\000\000\000"-
#33554432	pulse  cov: 678 ft: 1698 corp: 515/69Kb lim: 4580 exec/s: 299593 rss: 43Mb
#34242049	REDUCE cov: 678 ft: 1698 corp: 515/69Kb lim: 4580 exec/s: 300368 rss: 43Mb L: 133/2084 MS: 4 CMP-EraseBytes-EraseBytes-ChangeBinInt- DE: "\322\000\000\000\000\000\000\000"-
#34371691	REDUCE cov: 678 ft: 1698 corp: 515/69Kb lim: 4580 exec/s: 298884 rss: 43Mb L: 183/2084 MS: 2 PersAutoDict-EraseBytes- DE: "\011\000\000\000\000\000\000\000"-
#34386261	REDUCE cov: 678 ft: 1698 corp: 515/69Kb lim: 4580 exec/s: 299010 rss: 43Mb L: 230/2084 MS: 5 EraseBytes-ChangeBinInt-InsertByte-PersAutoDict-ChangeBinInt- DE: "x\201\370\001"-
#34449947	NEW    cov: 678 ft: 1699 corp: 516/69Kb lim: 4580 exec/s: 299564 rss: 43Mb L: 235/2084 MS: 1 CopyPart-
#34620879	NEW    cov: 678 ft: 1700 corp: 517/69Kb lim: 4580 exec/s: 298455 rss: 43Mb L: 124/2084 MS: 2 ChangeASCIIInt-CopyPart-
#34787665	REDUCE cov: 678 ft: 1700 corp: 517/69Kb lim: 4580 exec/s: 299893 rss: 43Mb L: 1121/2084 MS: 1 EraseBytes-
#35343296	NEW    cov: 678 ft: 1701 corp: 518/70Kb lim: 4580 exec/s: 299519 rss: 43Mb L: 235/2084 MS: 1 CopyPart-
#35410464	REDUCE cov: 678 ft: 1701 corp: 518/70Kb lim: 4580 exec/s: 300088 rss: 43Mb L: 200/2084 MS: 3 EraseBytes-ChangeBinInt-ChangeBit-
#35632175	NEW    cov: 678 ft: 1702 corp: 519/70Kb lim: 4580 exec/s: 299430 rss: 43Mb L: 235/2084 MS: 1 CopyPart-
#35933655	REDUCE cov: 678 ft: 1702 corp: 519/70Kb lim: 4580 exec/s: 299447 rss: 43Mb L: 124/2084 MS: 5 ChangeBit-EraseBytes-PersAutoDict-PersAutoDict-CopyPart- DE: "e\000\000\000\000\000\000\000"-"\377\377\377\377\377\377\377\377"-
#36006639	REDUCE cov: 678 ft: 1702 corp: 519/70Kb lim: 4580 exec/s: 300055 rss: 43Mb L: 148/2084 MS: 4 EraseBytes-InsertByte-ChangeBinInt-InsertByte-
#36024364	DONE   cov: 678 ft: 1702 corp: 519/70Kb lim: 4580 exec/s: 297722 rss: 43Mb
###### Recommended dictionary. ######
"\014\000\000\000\000\000\000\000" # Uses: 81641
"\001\000\000\000" # Uses: 87339
"\377\377\377\377\377\377\377\003" # Uses: 66002
"y\000\000\000\000\000\000\000" # Uses: 65997
"\001\000\000\000\000\000\000\010" # Uses: 65932
"\377\377\377\377\377\377\377\377" # Uses: 66148
"\377\377\377\377\377\377\377L" # Uses: 66239
"\000\000\000\000\000\000\000l" # Uses: 65852
"+CP\000" # Uses: 66134
"\037\000\000\000\000\000\000\000" # Uses: 65912
"aCNP" # Uses: 65485
"TACN" # Uses: 66159
"\000\000\000\000\000\000\000\001" # Uses: 66011
"a\377\377\006" # Uses: 66108
"\000\000\000\000\000\000\000\000" # Uses: 66437
"\000\000\000\000\000\000\000\010" # Uses: 65474
"B\000\000\014" # Uses: 65672
"PNCA" # Uses: 65560
"\024\000\000\000\000\000\000\000" # Uses: 65770
"\002\000\000\000\000\000\000\000" # Uses: 65152
"\376\377\377\377" # Uses: 65590
"\000\000\000\000\000\000\000\003" # Uses: 65566
"\001\000\000\000\000\000\000\000" # Uses: 65089
"\007C\000\000" # Uses: 65322
"\377\377\377\377\377\377\377+" # Uses: 64051
"\011\000\000\000\000\000\000\000" # Uses: 63807
"\001\000\000\000\000\000\000\032" # Uses: 63591
"JCNP" # Uses: 64088
"\003\000\000\000\000\000\000\000" # Uses: 63774
"[\000\000\000\000\000\000\000" # Uses: 64370
"\377\377\377\377\377\377\377\007" # Uses: 63184
"$\000\000\000\000\000\000\000" # Uses: 63167
",\000\000\000\000\000\000\000" # Uses: 61722
"BCNP" # Uses: 61428
"\002\000" # Uses: 60947
"\270CNP" # Uses: 61145
"\000\000\207\034" # Uses: 61027
",NC=" # Uses: 60744
"x\201\370\001" # Uses: 60915
"QNC\331" # Uses: 60782
":\000\000\000" # Uses: 60541
"\013\000\000\000\000\000\000\000" # Uses: 60065
"~||{" # Uses: 58336
"#\002\000\000\000\000\000\000" # Uses: 51654
"\000\000\000\000\000\000\000\272" # Uses: 51176
"ONCA" # Uses: 49359
"\325\000\000\000\000\000\000\000" # Uses: 45218
"HCNP" # Uses: 44651
"\213\000\000\000\000\000\000\000" # Uses: 39563
"\233\000\000\000\000\000\000\000" # Uses: 37321
"\241\000\000\000\000\000\000\000" # Uses: 33420
"\201\000\000\000\000\000\000\005" # Uses: 33267
"e\000\000\000\000\000\000\000" # Uses: 30342
"\236\000\000\000\000\000\000\000" # Uses: 27910
"~\000\000\000\000\000\000\000" # Uses: 18009
"\321\000\000\000\000\000\000\000" # Uses: 14910
"XWWV" # Uses: 14905
"\001\000\000\000\000\000\000\024" # Uses: 12804
"\001\000\000\002" # Uses: 12711
"\361\000\000\000\000\000\000\000" # Uses: 12369
"\322\000\000\000\000\000\000\000" # Uses: 2660
###### End of recommended dictionary. ######
Done 36024364 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.QJzTvU6FRn corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.bQCSliFB6t corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 122
```
"\001\000\000\000\000\000\000 " # Uses: 3636
"\001\000\000\000\000\000\000\023" # Uses: 3716
"-\001\000\000\000\000\000\000" # Uses: 3715
"\003\000" # Uses: 3633
"!\000\000\000\000\000\000\000" # Uses: 3612
"\000\000\000\000\000\000\000\026" # Uses: 3645
"\220\223\000\000\000\000\000\000" # Uses: 3653
"\001\000\000\000\000\000\000\010" # Uses: 3634
"\000\000\000\000\000\000\000\020" # Uses: 3576
"@\000\000\000\000\000\000\000" # Uses: 3689
"\000\000\000\003" # Uses: 3578
"\015\000\000\000\000\000\000\000" # Uses: 3590
"\000\000\000\000\000\000\0001" # Uses: 3616
"\"\000\000\000\000\000\000\000" # Uses: 3608
"\016\000\000\000\000\000\000\000" # Uses: 3423
"\212\000\000\000\000\000\000\000" # Uses: 3431
"/\000\000\000\000\000\000\000" # Uses: 3371
"\003\377\377\377\377\377\377\377" # Uses: 3406
"\377\377\377\377\377\377\377\017" # Uses: 3325
"\001\000\000\000\000\000\000@" # Uses: 3506
"\377\377\377\377\377\377\000\000" # Uses: 3432
"~\377\377\377\377\377\377\370" # Uses: 3340
"\001\000\000\000\000\000\000\017" # Uses: 3338
"\031\000\000\000\000\000\000\000" # Uses: 3234
"\001\000\000\000\000\000\000\022" # Uses: 3347
"v\000\000\000\000\000\000\000" # Uses: 3359
"\377\377\377\377\377\006\241\213" # Uses: 3294
"\004\000" # Uses: 3280
"A\000\000\000\000\000\000\000" # Uses: 3280
"\000\000\000\000\000\000\000 " # Uses: 3309
"\000\000\000\000\000\000\000\202" # Uses: 3119
"\001\000\000\000\000\000\000l" # Uses: 3071
"\266\001\000\000\000\000\000\000" # Uses: 3115
"2\000\000\000\000\000\000\000" # Uses: 3177
"\001\000\000\000\000\000\000\004" # Uses: 3083
"\377\377\377\377\377\377\377\010" # Uses: 3118
"\377\377\377\377\377\377\377\006" # Uses: 3136
"\001\000\000\000\000\000\000\032" # Uses: 3083
"\001\000\000\000\000\000\000\005" # Uses: 2993
"\377\377\377\377\377\377\377\333" # Uses: 2906
"\377\377\377\377\377\377\377\037" # Uses: 2894
"\376\377\377\377\377\377\377\377" # Uses: 2785
"c\001\000\000\000\000\000\000" # Uses: 2733
"\000\000\000\000\000\000\000\230" # Uses: 2661
"\002\000\000\000\000\000\000\000" # Uses: 2621
"\000\000\000\000\000\000\000\210" # Uses: 2653
"\377\002" # Uses: 2615
"\356s\007\000\000\000\000\000" # Uses: 2572
"\000\000\000\000\000\000\000\004" # Uses: 2515
"\030\000\000\000\000\000\000\000" # Uses: 2471
"\004\377\377\377\377\377\377\377" # Uses: 2447
"\224\000\000\000\000\000\000\000" # Uses: 2479
"\001\000\000\003" # Uses: 2383
"q\000\000\000\000\000\000\000" # Uses: 2455
"\000\000\000\000\000\000\0005" # Uses: 2355
"\000\000\000\000\000\000\000@" # Uses: 2297
"\000\000\000\000\000\000\000\037" # Uses: 2290
"\377\377\377\377\377\377\377)" # Uses: 2294
"\377\377\377\377\377\377\3771" # Uses: 2340
"*\252\252\252\252\252\252\253" # Uses: 2159
"\371\377\377\377\377\377\377\177" # Uses: 2040
"TUUUUUUU" # Uses: 1998
"\000\000\000\000\000\000\000\013" # Uses: 1640
"\000\000\000\000\000\000\000\002" # Uses: 1557
"\226\000\000\000\000\000\000\000" # Uses: 1296
"3\000\000\000\000\000\000\000" # Uses: 1236
"\301\000\000\000\000\000\000\000" # Uses: 995
"\000\000\000\000\000\000\000F" # Uses: 1025
"<\000\000\000\000\000\000\000" # Uses: 991
"\377\377\377\377\377\377\377\007" # Uses: 938
"\376\377\377\377\377\377\377\003" # Uses: 771
"\245\002\000\000\000\000\000\000" # Uses: 768
"\377\377\377\377\377\377\377\201" # Uses: 801
")\252\252\252\252\252\252\253" # Uses: 742
"\000\000\000\000\000\000\0002" # Uses: 746
"\001\000\000\000\000\000\000\002" # Uses: 670
"\377\377\377\377\377\377\377:" # Uses: 273
"\000\000\000\000\000\000\000\007" # Uses: 286
###### End of recommended dictionary. ######
Done 8155753 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.bQCSliFB6t corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.9d6re8dU1B corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"O\000\000\000\000\000\000\000" # Uses: 2999
"\377\377\377\377\377\377C!" # Uses: 2923
"\233\001\000\000\000\000\000\000" # Uses: 3051
"\002\000\000\000" # Uses: 2907
"U\035\021" # Uses: 2970
"\220h\000\000\000\000\000\000" # Uses: 2881
"U\035\023" # Uses: 2950
"\377\012" # Uses: 2880
"\012\000\000\000" # Uses: 2917
"0!0\011\006\005+\016\003\002\032\005\000\004\0249\337\341\000\224%O?\361\317\236\321\323u\243~\223~* " # Uses: 2929
"\001\000\000\000\000%\316(" # Uses: 2857
"\001\000\000\000\000\000\005`" # Uses: 2878
"\001\000\000\006" # Uses: 2912
"0!0\011\006\005+\016\003\002\032\005\000\004\024\263\\s\320\3415r\0009B\262\254\241\217\3238lhY\021" # Uses: 2721
"\001\252\252\252\252\252\252\252" # Uses: 2768
"\376\377\377\351" # Uses: 2768
"\377\377" # Uses: 2854
"\177\000" # Uses: 2748
"U\035 " # Uses: 2774
"\377\377\000\256" # Uses: 2738
"\377\377\377\377\377\377\377\003" # Uses: 2726
"$\000\000\000\000\000\000\000" # Uses: 2597
"\001\000\000\000\000\000\000\214" # Uses: 2707
"0!0\011\006\005+\016\003\002\032\005\000\004\024\344\241\252\254\336f\235\315\245\375rd\201\312\2733\256\265\224\334" # Uses: 2654
"\001\000\000\000\000\000\000u" # Uses: 2599
"\001\031" # Uses: 2567
"\000\005" # Uses: 2552
"\017\000\000 " # Uses: 2525
"\235\001" # Uses: 2481
"D]\034[1\306\351\231\011fR>I\303\367s\300$\031\012" # Uses: 2488
"D\233\034[1\306\351\231+fR>I\303\367s\300$\031\012" # Uses: 2391
"\377\377\377\377\377\377\377\000" # Uses: 2330
"\377\026" # Uses: 2330
"\001\000\000\024" # Uses: 2290
"\001\000\000\000\000\000\014\236" # Uses: 2154
"\200\000" # Uses: 2181
"\366\377\377\377" # Uses: 2086
"4\203\000\000\000\000\000\000" # Uses: 2113
"\377\377\377\377\377\377\006\246" # Uses: 2059
"+\000\000\000\000\000\000\000" # Uses: 2022
"\316\246\365\177\343'\346e \360T\373U/6\3024\031\366I" # Uses: 1985
"\001\000\000\000\000\000\0003" # Uses: 1904
"\374\377\377\377\377\377\377\377" # Uses: 1753
"j\251m\203\245\012N\350\015\2719\020 \206<\316\314;\235\013" # Uses: 1697
"\013\000\000\000\000\000\000\000" # Uses: 1682
"=\000\000\000\000\000\000\000" # Uses: 1614
"\266L\205\020\326\375\234iQ\350i]\275i\226\376l\3460T" # Uses: 1619
"~\377\377\377\377\377\377\370" # Uses: 1644
"?\007" # Uses: 1650
"test intermediate c\301" # Uses: 1627
"0!0\011\006\005+\016\003\002\032\005\000\004\024\274\276\261\\e)\353\310N\233\\\347n\347\031ry\216\266|" # Uses: 1610
"\000\000\000\000\000\000\000\005" # Uses: 1439
"I\006\000\000\000\000\000\000" # Uses: 1546
"\377\377\377\377\377\377\377\232" # Uses: 1416
"U\035\013" # Uses: 1329
"\000\000\000\004" # Uses: 1323
"\354\377\377\377" # Uses: 1318
"\001\000\000\001" # Uses: 1221
"\312\001\000\000" # Uses: 1023
"\012\000" # Uses: 1015
"ua\000\000" # Uses: 927
"\017\001" # Uses: 895
"\017\000" # Uses: 879
"\375\320" # Uses: 864
"\345\026Beoyg\301\3421\372\021\331\\\002\222>\232c\223" # Uses: 766
"\000\000\000\007" # Uses: 701
"$\004\000\000\000\000\000\000" # Uses: 731
"\376\377\377\377" # Uses: 714
"|\014\000\000\000\000\000\000" # Uses: 559
"\377\377\377\377\377\377\377 " # Uses: 435
"\200\007\000\000\000\000\000\000" # Uses: 377
"\000\007" # Uses: 350
"0!0\011\006\005+\016\003\002\032\005\000\004\024\341\337\274H\031\342l\317E\002\036\354a\245\037\216\336\251N\344" # Uses: 284
"\370\377\377\377\377\377\377\177" # Uses: 264
"\000\000\000\030" # Uses: 249
"\006\000" # Uses: 78
"\001\000\000\000\000\000\000\016" # Uses: 63
"0!0\011\006\005+\016\003\002\032\005\000\004\024\230\325\362\346\342-\314\360\023\037!\221\341\237\201**g]\304" # Uses: 33
###### End of recommended dictionary. ######
Done 9296415 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.9d6re8dU1B corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.rs721I4y0v corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\020\000\000 " # Uses: 16288
"\224\001\000\000" # Uses: 16454
"\177\000\000\005" # Uses: 16390
"[\005" # Uses: 16664
"\000\003" # Uses: 16413
"U\035\011" # Uses: 16534
"5\002\000\000\000\000\000\000" # Uses: 15732
"\377\377\377\377\377\377\377Y" # Uses: 15720
"\001\000\000\000\000\000\000\003" # Uses: 15884
"\201\000\000\007" # Uses: 16107
"\026\000\000@" # Uses: 16431
"\204\001\000\000" # Uses: 16132
"\377\377\377\001" # Uses: 16195
"\201\000" # Uses: 16244
"+\006\001\005\005\007\001\001" # Uses: 15519
"\001\000\000\000\000\000\000\004" # Uses: 15707
"Uz\016" # Uses: 15922
"\000\000\000\030" # Uses: 16018
"\000\003\017" # Uses: 16294
"\005\000\000\000\000\000\000\000" # Uses: 15474
"\000\000\000\000\000\000\000@" # Uses: 15733
"+\006\001" # Uses: 16178
"\001\000\000\240" # Uses: 16070
"\377\377\377\377\377\377\377\003" # Uses: 15632
"\311\000" # Uses: 16080
"\001\000" # Uses: 16311
"3\035\016" # Uses: 16254
"\336?\000\300" # Uses: 16087
"\031\000\000\000" # Uses: 15895
",\000\000\000\000\000\000\000" # Uses: 15721
"\036\000\000@" # Uses: 16022
"*\206H\206\367\015\001\011" # Uses: 15708
"U\035 " # Uses: 16092
"\221\035\037" # Uses: 16102
"\000\000\000\000\000\000\000-" # Uses: 15819
"\001\000\000\000\000\000\003\313" # Uses: 15630
"\000\000\000\000\000\000\000Z" # Uses: 15401
"\300\000\000\036" # Uses: 15957
"\353\377\377\377" # Uses: 15978
"\000\000\000\004" # Uses: 15799
"\000\000\000\001" # Uses: 15562
"\201\000\000\000" # Uses: 15958
"Q\035\016" # Uses: 15147
"VUUUUUU\001" # Uses: 14524
"U\025#" # Uses: 15018
"\001\000\000\002" # Uses: 14427
"\002\000" # Uses: 14707
"U\035\036" # Uses: 13954
"\377\377\377\377\377\377\377\034" # Uses: 13478
"\000\000\000\240" # Uses: 14002
"\237\000\000\000" # Uses: 13688
"\007\000" # Uses: 13729
"&\000\000\000\000\000\000\000" # Uses: 13031
"A\035#" # Uses: 13463
"\377\377\377\377\377\377\377\006" # Uses: 12689
"\000\000\000\000\000\000\000\001" # Uses: 12320
"[\000\000\000\000\000\000\000" # Uses: 12358
"+\006]" # Uses: 11936
"\001\016" # Uses: 11570
"\240\000\000\001" # Uses: 11410
"\000\000\000\000\000\000\000:" # Uses: 11082
"\001\030" # Uses: 11260
"\000\025" # Uses: 10517
"\003\000" # Uses: 10069
"\037\000\000\020" # Uses: 7947
"w\006\001\004\001\2027\025\007" # Uses: 7600
"\377\377\377\326" # Uses: 6899
"\000\315" # Uses: 6958
"\000\000\000\000\000\000\000*" # Uses: 6283
"\200\000" # Uses: 5298
")\000\000\000" # Uses: 4998
"\011\000\000\000\000\000\000\000" # Uses: 2225
"\002\000\000\240" # Uses: 2146
"S\000\000\000\000\000\000\000" # Uses: 1114
"U\035\025" # Uses: 1214
"/\000\000\000\000\000\000\000" # Uses: 1027
"\377\377\377\237" # Uses: 425
"\201\000\000\010" # Uses: 208
###### End of recommended dictionary. ######
Done 21045394 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.rs721I4y0v corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.hUcbrbyfAn corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377\377" # Uses: 14405
"\001\000\000\000\000\000\000\315" # Uses: 14376
"\377\377\377U" # Uses: 14450
"\377\377" # Uses: 14448
"\376\377\377\377" # Uses: 14251
"\376\376" # Uses: 14479
"\007\000\000\000\000\000\000\000" # Uses: 14276
"\000\000\000\000\000\000a\377" # Uses: 14393
"\000\377" # Uses: 14513
"\000\000\000\000\000\000\000\202" # Uses: 14471
"\022\000" # Uses: 14607
"\000\000\000\000\000\000\000\000" # Uses: 14349
"\000\000\000\000\000\000\000\010" # Uses: 14146
"\003\000\000\000\000\000\000\000" # Uses: 14410
"\375\377" # Uses: 14302
"\000\000\375\320" # Uses: 14249
"\376\377\377\377\377\377\377\377" # Uses: 14227
"\000\000\000\000\000\000\000(" # Uses: 14101
"\010\000\000\000\000\000\000\000" # Uses: 14370
"\377\377\377\377\377\377\377\007" # Uses: 14146
"\001\000\000\000\000\000\000\000" # Uses: 14275
"\000\006" # Uses: 14498
"\021\000" # Uses: 14334
"\001\000\375\320" # Uses: 13994
"\000\000\000\200" # Uses: 14048
"\237\000\000\000\000\000\000\000" # Uses: 14168
"\014\000\000\000\000\000\000\000" # Uses: 14078
"\377\377\377\377" # Uses: 14274
"\000\200" # Uses: 14168
"\005\000\000\000" # Uses: 14084
"\000\000\000\023" # Uses: 14168
"\001c" # Uses: 14315
")\000\000\000" # Uses: 14084
"\001\200" # Uses: 14189
"Y\000" # Uses: 14147
"\000\000\000\000" # Uses: 14064
"\035\000" # Uses: 13949
"o\000" # Uses: 14004
"\376\377\000\000" # Uses: 13792
"f\000\000\000" # Uses: 14023
"\377\377\377\377\377\377\377\017" # Uses: 13835
"\020\000" # Uses: 13855
"\020\000\000\000\000\000\000\000" # Uses: 13648
"\000\000\000\000\000\000\000\\" # Uses: 13589
"\012\000\000\000\000\000\000\000" # Uses: 13705
"\000\000\000I" # Uses: 13430
"\021\000\000\000\000\000\000\000" # Uses: 13418
"\201\000" # Uses: 13526
"\001\000\000\000\000\000\000\004" # Uses: 13349
"\037\000\000\020" # Uses: 13361
"\377\377\377J" # Uses: 13367
"\377\377\377\377\377\377\377\023" # Uses: 13156
"N\000\000\000" # Uses: 12966
"\000\000\000\021" # Uses: 12742
"\377\377\374\320" # Uses: 12818
"\377r" # Uses: 12701
"e\000" # Uses: 12443
"\001\000\000\007" # Uses: 12469
"\001\000\000\200" # Uses: 12386
"w\000" # Uses: 12431
"\254\000\000\000\000\000\000\000" # Uses: 12095
"\236\000\000\000\000\000\000\000" # Uses: 11918
"\007\000" # Uses: 11065
"\377\377\377\377\377\377\3776" # Uses: 10843
"\000\000\000\000\000\000\002s" # Uses: 10773
"\376\320" # Uses: 10560
"\377\020" # Uses: 9842
"\017\000\000@" # Uses: 9406
"\000\000\000O" # Uses: 9147
"\001\000\000\000\000\000\000\020" # Uses: 8134
"\001\000" # Uses: 5734
"\377\377\377\177" # Uses: 5492
"\026\000\000\000" # Uses: 4290
"\377\377\000\000" # Uses: 2882
"\000\000\375\360" # Uses: 2054
"\001\000\000\000\000\000\001)" # Uses: 1984
"\000\000\000\000\000\000\000\002" # Uses: 1976
"\252\252\252\252\252\252\252\012" # Uses: 634
###### End of recommended dictionary. ######
Done 11473069 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.hUcbrbyfAn corpus/parse_name`
```

