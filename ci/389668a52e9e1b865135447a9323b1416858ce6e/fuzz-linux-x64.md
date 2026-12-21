# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 389668a52e9e1b865135447a9323b1416858ce6e
run: https://github.com/NDevTK/APIClient/actions/runs/50892561321 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 16
```
  Downloaded libc v0.2.186
  Downloaded rustc_version v0.4.1
  Downloaded cfg-if v1.0.4
  Downloaded semver v1.0.28
  Downloaded strsim v0.11.1
  Downloaded serde_spanned v1.1.1
  Downloaded anstyle-query v1.1.5
  Downloaded cargo_metadata v0.23.1
  Downloaded serde_core v1.0.228
  Downloaded equivalent v1.0.2
  Downloaded zmij v1.0.21
  Downloaded itoa v1.0.18
  Downloaded rustix v1.1.4
  Downloaded clap_builder v4.6.0
  Downloaded toml_writer v1.1.1+spec-1.1.0
  Downloaded cargo-platform v0.3.3
  Downloaded heck v0.5.0
  Downloaded once_cell v1.21.4
  Downloaded toml_datetime v1.1.1+spec-1.1.0
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded crossbeam-epoch v0.9.18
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
   Compiling getrandom v0.4.2
   Compiling serde v1.0.228
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle-query v1.1.5
   Compiling colorchoice v1.0.5
   Compiling serde_json v1.0.150
   Compiling camino v1.2.2
   Compiling thiserror v2.0.18
   Compiling rustix v1.1.4
   Compiling rayon-core v1.13.0
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling anyhow v1.0.102
   Compiling itoa v1.0.18
   Compiling strsim v0.11.1
   Compiling bitflags v2.11.1
   Compiling winnow v1.0.3
   Compiling linux-raw-sys v0.12.1
   Compiling heck v0.5.0
   Compiling cfg-if v1.0.4
   Compiling current_platform v0.2.0
   Compiling memchr v2.8.0
   Compiling clap_lex v1.1.0
   Compiling clap_builder v4.6.0
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling cargo-platform v0.3.3
   Compiling serde_spanned v1.1.1
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling once_cell v1.21.4
   Compiling fastrand v2.4.1
   Compiling toml v1.1.2+spec-1.1.0
   Compiling tempfile v3.27.0
   Compiling rayon v1.12.0
   Compiling cargo_metadata v0.23.1
   Compiling clap v4.6.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 15.38s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## brotli_decoder
command: cargo fuzz run -s none brotli_decoder /tmp/tmp.1jQNdIMhA5 corpus/brotli_decoder -- -max_total_time=120
exit: 0
seconds: 195
```
"\016\000\000\000" # Uses: 229
"\001\000\023>" # Uses: 228
"\001\000\000\000\000\000\000\223" # Uses: 233
"\016\000" # Uses: 225
"\000\005" # Uses: 237
"\031\000\000\000\000\000\000\000" # Uses: 258
"\000\004" # Uses: 232
"\376\002\000\000\000\000\000\000" # Uses: 249
"\001\000\000\000\000\000\000q" # Uses: 214
"\377\377\377\377\377\377\000\012" # Uses: 222
"\011\000\000\000\000\000\000\000" # Uses: 222
"w\000" # Uses: 235
"\377\000\000\000" # Uses: 235
"*\000\000\000\000\000\000\000" # Uses: 218
"\003\301" # Uses: 215
"\001\000\002\320" # Uses: 216
"I\000\000\000" # Uses: 200
"\000\002\000\000" # Uses: 236
"\277\002\000\000\000\000\000\000" # Uses: 193
"\001-" # Uses: 217
"\377\016" # Uses: 209
"\377\377\377\377" # Uses: 204
"\001\000\000\001" # Uses: 227
"\001\000\006\016" # Uses: 187
"\000\000\000\000\000\000\000\006" # Uses: 182
"\001{" # Uses: 196
"\027\000\000\000" # Uses: 185
"\023\316" # Uses: 178
"\000\000\000\000\000\000\000\341" # Uses: 180
"\377\377\377\035" # Uses: 177
"z\000\000\000" # Uses: 204
"U\000\000\000\000\000\000\000" # Uses: 178
"\002\226\000\000\000\000\000\000" # Uses: 177
"\021\000\000\000" # Uses: 177
"\004\377\377\377\377\377\377\377" # Uses: 188
"\377\377\377\377\377\377\377\310" # Uses: 181
"\000\000\000\000\000\000\014\014" # Uses: 174
"\000\000\000\000\000\000\000\001" # Uses: 149
"\377\377\377\027" # Uses: 140
"\020\000\000\000" # Uses: 142
"\360\004\000\000\000\000\000\000" # Uses: 144
"\001\000" # Uses: 145
"\377\377\377\377\377\377\001 " # Uses: 154
"\377\003" # Uses: 155
"\002|" # Uses: 157
"\001\000\000\000\000\000\000\003" # Uses: 146
"y\000\000\000\000\000\000\000" # Uses: 126
"\377\377\377\377\377\377\377\000" # Uses: 142
"9\000\000\000\000\000\000\000" # Uses: 120
"\357\377\377\377" # Uses: 128
"\000\000\000\006" # Uses: 133
"\001\000\000\000\000\000\000\024" # Uses: 115
"\001\000\000\002" # Uses: 93
"\375\377\377\377" # Uses: 80
"\000\016" # Uses: 88
"\000\336" # Uses: 77
"\000\000\000\000\000\000\000\007" # Uses: 74
"r\000\000\000\000\000\000\000" # Uses: 69
"\003\000\000\000" # Uses: 77
"\377\377\377\377\377\377\377#" # Uses: 63
"\000\002" # Uses: 71
"\377\377\377\377\377\377\377\021" # Uses: 57
"\001\000\000\000\000\000\000<" # Uses: 42
"\000\006" # Uses: 57
"\031\000" # Uses: 51
"\000\000\000\360" # Uses: 34
"A\000" # Uses: 31
"\000\000\000\000\000\000\0001" # Uses: 33
"_\000" # Uses: 24
"\001\000\000\000\000\000\002x" # Uses: 26
"\376\377\377\377\377\377\377\003" # Uses: 18
"\000\026" # Uses: 24
"\004\000\000\000" # Uses: 15
"\376\377\377\377\377\377\377\017" # Uses: 10
"\377\000o\263" # Uses: 14
".\000" # Uses: 2
"\377f\355^" # Uses: 1
"\001\000\000\000" # Uses: 2
###### End of recommended dictionary. ######
Done 525678 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/brotli_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/brotli_decoder/ -max_total_time=120 /tmp/tmp.1jQNdIMhA5 corpus/brotli_decoder`
```

## cert_verify_proc_builtin
command: cargo fuzz run -s none cert_verify_proc_builtin /tmp/tmp.wX3qFAWdN9 corpus/cert_verify_proc_builtin -- -max_total_time=120
exit: 0
seconds: 121
```
"\033\000" # Uses: 1918
"U\035\030" # Uses: 1904
"\012\000\000\000\000\000\000\000" # Uses: 1974
"U\035%" # Uses: 1964
"\015\000" # Uses: 1882
"\030\000\000\000" # Uses: 1884
"\377\377\377\177" # Uses: 1933
"\010\000\000\000\000\000\000\000" # Uses: 1949
" \000\000\020" # Uses: 1829
"\000\000\000\010" # Uses: 1789
"\004\000" # Uses: 1833
"\025\000\000\000\000\000\000\000" # Uses: 1861
"\000\000\000\000\000\000\000\024" # Uses: 1784
"\000\000\000\023" # Uses: 1794
"\200\000\000\000" # Uses: 1848
"\352\000" # Uses: 1786
"\000\000\000\000\000\000\000\001" # Uses: 1776
"\021\001\000\000\000\000\000\000" # Uses: 1743
"\001\351" # Uses: 1703
"U\035\037" # Uses: 1717
"\301\000\000\034" # Uses: 1700
"U\0359" # Uses: 1786
"\017\000\000 " # Uses: 1744
"\236\003\000\000\000\000\000\000" # Uses: 1655
"\377\377\377)" # Uses: 1646
"\001\006" # Uses: 1599
"&\006\001" # Uses: 1588
"\201\000\000\000" # Uses: 1566
"\377\377\377\032" # Uses: 1610
"\021\000\000\000" # Uses: 1571
"\237\000\000\013" # Uses: 1596
"\240\000\000\003" # Uses: 1610
"\261\000\001\000\000\000\000\000" # Uses: 1504
"\210\002" # Uses: 1467
"\024\000" # Uses: 1524
"\030\000" # Uses: 1500
"\270\003\000\000\000\000\000\000" # Uses: 1426
"\001\000\000\023" # Uses: 1398
"\363=\215\266\326\026`\027\274\343y\010\277\350\320ax\216\014\000" # Uses: 1443
"4333333\003" # Uses: 1433
"\374\377\377\377" # Uses: 1384
"\373\377\377\377" # Uses: 1252
"\375\377\377\377" # Uses: 1266
"\023\000\000\000" # Uses: 1145
"\025\000\000\000" # Uses: 1117
"\000\027" # Uses: 1124
"\377\377\377\377\377\377\377\012" # Uses: 1113
"?\000\000\000\000\000\000\000" # Uses: 1178
"10\000\000\000\000\000\000" # Uses: 1084
"\002\000\000\240" # Uses: 1114
"\014\000" # Uses: 1070
"\377\377\377\377\377\377\377\026" # Uses: 978
"\001\024" # Uses: 973
"\006\000\000\000\000\000\000\000" # Uses: 945
"\377\377\377\010" # Uses: 984
"0\015;\011*\206H\206\367\015\001\001\013\005\000" # Uses: 944
"\000\346" # Uses: 961
"\377&" # Uses: 983
"\375\377" # Uses: 948
"\034\000\000\000\000\000\000\000" # Uses: 867
"\377\377\376\376" # Uses: 836
"\377\023" # Uses: 865
"\000\000\000\000\000\000\000\004" # Uses: 839
"\000\351" # Uses: 763
"\035U%" # Uses: 766
"\001\014" # Uses: 801
"\007\000" # Uses: 683
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \352i\232T&j\011R\\!\216\266\354zU\261\272\331:\276\253gx\033\260%Kh\325!f[" # Uses: 716
"\016\000" # Uses: 686
"\000\000\000\000" # Uses: 681
"\000\000\000\000\000\000\000\002" # Uses: 703
"+\000" # Uses: 532
"\013\000\000\000" # Uses: 460
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \026G\006B\341p\276\004I\267\231\364\033\301\273d\001*P\314$\252Oa\314\012\374_\2303\225G" # Uses: 508
"\377\377\377\377\377\377\377\001" # Uses: 231
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 ,\342\352\017$\305\204G*H6t\027*>T\002x\276\322\314\366\033\026\007\0071\301\306Z'\234" # Uses: 185
"\000\016" # Uses: 31
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \203R\0347]\323\177\324b\264\333\203\3013\316\036\013\011]U\002\010\240\266me%O\017\2561k" # Uses: 18
###### End of recommended dictionary. ######
Done 3965685 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/cert_verify_proc_builtin -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/cert_verify_proc_builtin/ -max_total_time=120 /tmp/tmp.wX3qFAWdN9 corpus/cert_verify_proc_builtin`
```

## certificate_policies
command: cargo fuzz run -s none certificate_policies /tmp/tmp.WIT3WLHKV3 corpus/certificate_policies -- -max_total_time=120
exit: 0
seconds: 122
```
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\000" # Uses: 95225
"\377\377\377\377\377\377\377\001" # Uses: 95852
"\000\000\000\000" # Uses: 96915
"\000\000" # Uses: 98046
"\377\377\377\377\377\377\377\377" # Uses: 95060
"\000\000\000\000\000\000\000\000" # Uses: 95553
"\377\377\377\377" # Uses: 97238
"\000\000\000\000\000\000\000=" # Uses: 94997
"\001\000" # Uses: 97626
"\037\000\000\025" # Uses: 97339
"<\000\000\000\000\000\000\000" # Uses: 94762
"\002\000\000\200" # Uses: 97234
"\006\002\206*" # Uses: 96692
"\001\000\000\006" # Uses: 96905
"\001\000\000\000" # Uses: 97005
"\200\000\000\027" # Uses: 96757
"\201\000" # Uses: 97709
"\000\000\000\002" # Uses: 96985
"\370\377\377\377\377\377\377\177" # Uses: 95327
"'\000\000\000\000\000\000\000" # Uses: 94869
"*\244" # Uses: 97805
"\021\000\000 " # Uses: 96845
"\031\000\000 " # Uses: 97078
"*\033" # Uses: 97532
"*\004" # Uses: 97097
"*@" # Uses: 97592
"\003\000\000\000\000\000\000\000" # Uses: 95262
"\000\000\000\000\000\000\000\002" # Uses: 95729
"\012\000\000\000\000\000\000\000" # Uses: 95155
"\023*" # Uses: 98219
"\177\000\000\000" # Uses: 96462
"\017\000\000\000" # Uses: 96626
"\037\000\000\020" # Uses: 96110
"\013\000" # Uses: 97724
"\377\377\377\001" # Uses: 97093
"*\023" # Uses: 97241
" \000\000\020" # Uses: 96930
"*\00300\0140\313\006\002*\003\0040\006\002*\004\031https://example.com/1_2_" # Uses: 77997
"v\000\000\000\000\000\000\000" # Uses: 94923
"*\00300\0140\313\006\002*\0030\004\006\002*\004\031https://example.com/1_2_" # Uses: 77491
"\000\000\000\000\000\000\000]" # Uses: 94674
"\200\000\000\000" # Uses: 96571
"\001\000\000\016" # Uses: 97009
"\025\000" # Uses: 96969
"*\014" # Uses: 96957
"\241\004" # Uses: 96989
"\005\000\000\000" # Uses: 96205
"*\003" # Uses: 97232
"*:" # Uses: 97388
"\025\000\000\000" # Uses: 96772
"\376\377\377\377\377\377\377\377" # Uses: 93740
"\014\000\000 " # Uses: 94794
"*7" # Uses: 95637
"@\000\000\013" # Uses: 94816
"\377\377\377\377\377\377\377C" # Uses: 93015
"\177\000\000\001" # Uses: 94223
"|\000\000\000\000\000\000\000" # Uses: 91951
"\011\000\000\200" # Uses: 93482
"\000\014" # Uses: 90618
"/\000\000\000\000\000\000\000" # Uses: 86026
"\033\000\000\340" # Uses: 86631
"\355\003" # Uses: 86754
"\022\000\000\000\000\000\000\000" # Uses: 83322
"\000\000\000\007" # Uses: 79946
"*\013" # Uses: 78116
"0\002\004&0$\006\010+\006\001\005\005%\002\001\026\030http://[xa\001\000\000\000\000\000\000]/0_2_4" # Uses: 60109
"\016\000\000\340" # Uses: 68898
"@\000\000\004" # Uses: 67848
"\001\000\000\000\000\000\001\200" # Uses: 49668
"5\000\000\000\000\000\000\000" # Uses: 46878
"\013\000\000\000\000\000\000\000" # Uses: 44190
"\001\001" # Uses: 32299
"\012\003" # Uses: 32215
"\"\003" # Uses: 32420
"\242," # Uses: 32147
"0r" # Uses: 31950
"\376\377\377\377" # Uses: 29780
###### End of recommended dictionary. ######
Done 77606936 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/certificate_policies -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/certificate_policies/ -max_total_time=120 /tmp/tmp.WIT3WLHKV3 corpus/certificate_policies`
```

## crl
command: cargo fuzz run -s none crl /tmp/tmp.RxHVqhHtO9 corpus/crl -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000\000\000\000\000\214" # Uses: 5967
"\000\000\000\000\000\000\000\000" # Uses: 5982
"\001\025" # Uses: 5915
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 .\362]_\203|H\255\345\345\365\336\206U\000\2163\"\274K\263V\025\332\022\235\313\336\022\0164Z" # Uses: 5954
"1\0350\033\006\003U\004\003\014\024test \267\222termediate ca" # Uses: 5843
"U\035%" # Uses: 6055
"\014\000\000\000\000\000\000\000" # Uses: 5866
"1\0350\033\006\003U\004\003\014\024qest intermediate ca" # Uses: 5891
"\001\004" # Uses: 5856
"\017\000\000\000" # Uses: 5858
"\001\000\000\000\000\000\000," # Uses: 5962
"\377\377\377\377\377\377\000\340" # Uses: 5739
"\001\000\000\237" # Uses: 5710
"\030\000" # Uses: 5709
"\377\377\377\001" # Uses: 5767
"\015\000" # Uses: 5701
"\001\000\000\000\000\000\000!" # Uses: 5861
"\000\000\000\000\000\000\006:" # Uses: 5619
"U\035:" # Uses: 5758
"\007\000\000\000\000\000\000\000" # Uses: 5624
"U\035\021" # Uses: 5734
"\000\000\000\000\000\000\000\013" # Uses: 5748
"\001\000" # Uses: 5772
"B\000\000\000\000\000\000\000" # Uses: 5479
"\023\000\000@" # Uses: 5480
"U\035\306" # Uses: 5464
"\377\377\377\017" # Uses: 5376
"\000\000\000\000\000\000\001\376" # Uses: 5477
"\177\377\377\377\377\377\377\377" # Uses: 5379
"\020\035\037" # Uses: 5413
"\352\001\000\000\000\000\000\000" # Uses: 5311
"\377\013" # Uses: 5361
"\004\000" # Uses: 5486
"\377\377\000\312" # Uses: 5311
"\000\000\000\035" # Uses: 5225
"\377\377\377\377\377\377\377\230" # Uses: 5204
"\000\000\000\000\000\000\000\024" # Uses: 5169
"1\0350\033\006\003U\004\003\014\024test intermedia\377e ca" # Uses: 5044
"\000\000\000\000\000\000\000\010" # Uses: 5076
"\000\000\001\000\000\000\000\000" # Uses: 5057
"U\025\037" # Uses: 5043
"\000\032" # Uses: 4984
"\037\000" # Uses: 5009
"\377\000\000\000\000\000\000\000" # Uses: 5012
"\000\000\000\360" # Uses: 4979
"1\0350\033\006\003U\004\003\014\024test intermeciate ca" # Uses: 4634
"\200\000" # Uses: 4759
"\001\000\000\036" # Uses: 4617
"\346\000\000\000\000\000\000\000" # Uses: 4569
"!\000\000\020" # Uses: 4780
"\001\026" # Uses: 4686
"\352\000\000\000\000\000\000\000" # Uses: 4637
"\000\000\000\000\000\000\000\350" # Uses: 4455
"\377\377\377\200" # Uses: 4498
"\001\000\000\006" # Uses: 4457
"\377&" # Uses: 4191
"\027\000\000\300" # Uses: 4228
"\000\000\000\000\000\000\000g" # Uses: 4195
"\005\001\000\000\000\000\000\000" # Uses: 4007
"\000\004" # Uses: 3971
"\021\000\000\000" # Uses: 3979
"\377\027" # Uses: 3802
"\014\000\000@" # Uses: 3737
"\377\377\377\035" # Uses: 3621
"\377\377\377\016" # Uses: 3413
"\377\004" # Uses: 3415
"U$\037" # Uses: 3188
"U\035\367" # Uses: 2908
"\376\377\377\377" # Uses: 2955
"E\001" # Uses: 2851
"\377\377\377\020" # Uses: 2683
"\335\001\000\000" # Uses: 2516
"\377\024" # Uses: 2426
"\001\014" # Uses: 1863
"\001\000\000\000\000\000\001\337" # Uses: 1369
"\024\000\000@" # Uses: 1337
"\021\000\000\000\000\000\000\000" # Uses: 871
"\321\266\006\000\000\000\000\000" # Uses: 487
###### End of recommended dictionary. ######
Done 9664309 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl/ -max_total_time=120 /tmp/tmp.RxHVqhHtO9 corpus/crl`
```

## crl_set
command: cargo fuzz run -s none crl_set /tmp/tmp.pCkj2eIXFJ corpus/crl_set -- -max_total_time=120
exit: 0
seconds: 122
```
"lockedS" # Uses: 9892
"ContentType" # Uses: 9620
"\376\377\377\375" # Uses: 9577
"\000\000\000\005" # Uses: 9398
"Viesxon" # Uses: 9357
"\001\000\000\000\000\000\0008" # Uses: 9471
"\000\000\000\000\000\024\222^" # Uses: 9004
"\000\000\000\013" # Uses: 9202
"\020\000\000\000\000\000\000\000" # Uses: 9168
"\343\000\000\000\000\000\000\000" # Uses: 9099
"\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\017\333\264z\230\000\000\000\000\000\000\000\000\000\000\000\000" # Uses: 8997
"\377\377\377\370" # Uses: 9108
"\007\000\000\000" # Uses: 8821
"BlockedSPK" # Uses: 8741
"\001\000\000U" # Uses: 8825
"\377\377\377\377\377\377\377\000" # Uses: 8692
"\372\000\276\307=\331\227\225\337\021b\307\211\230p\004\302l\277\220\257M\264B\366b \336A5J\311" # Uses: 8785
"\334\377\377\377" # Uses: 8579
"6\316u\355\352\200o\011\205\024V\203)NT\333\337\360/\310!\207\014\365\006z0\215\025\004\276:" # Uses: 8645
"\001\000\000\000\000\000\000O" # Uses: 8429
"\377\377\377\377\377\377\377]" # Uses: 8462
"\001\000\000\000\000\000\000\006" # Uses: 8572
"\377\377\377\377\377\377\377\257" # Uses: 8216
"LimitedSLimitedSubjubjects" # Uses: 8111
"%\000\000\000\000\000\000\000" # Uses: 7825
"\000\000\000\237" # Uses: 7949
"\001\000\000\000\000\000\000\204" # Uses: 7952
"_ersion" # Uses: 7766
"SeltaFr" # Uses: 7639
"\377\377\377\377\377\377\377\022" # Uses: 7469
"ConentType" # Uses: 7412
"NotAfter" # Uses: 7446
"Ve]ionyp" # Uses: 7399
"\013\000\000\000" # Uses: 7502
"\001\000\000\006" # Uses: 7290
"\000\000\000\012" # Uses: 7159
"\377\017" # Uses: 7233
"\001\000\000\000\000\026\366\267" # Uses: 6980
"\021\000" # Uses: 6710
"\031\000\000\000\000\000\000\000" # Uses: 6929
"BLockedSPKIs" # Uses: 6851
"\001\000\000\000\000\000\0016" # Uses: 6664
"\377\377\377\377\377\377\377\377\377\377\377\377lockedS\377\377\377\377\377\377\377\377\377\377\377\377\377" # Uses: 6821
"+\367\000\000" # Uses: 6512
"Deltm" # Uses: 6427
"\000\010" # Uses: 6583
"v\006\000\000\000\000\000\000" # Uses: 6336
"\377\377\377\377\377\377\377\032" # Uses: 6370
"+NumPa2ents" # Uses: 6381
"\377\377\377\377\377\377\377\227" # Uses: 6165
"\377\377\377T" # Uses: 6036
"\015\000\000\000" # Uses: 6351
"\014\000" # Uses: 5986
"LimitedSubjects" # Uses: 5837
"BlockedS" # Uses: 5796
"Vn" # Uses: 5374
"DeltaFion" # Uses: 4796
"\377\377\377\377\377\377\377\014" # Uses: 4662
"\000\000\000\367" # Uses: 4316
"\001\000\000\004" # Uses: 4184
"?\034\224 \000\000\000\000" # Uses: 4163
"\000\000\000\000\000\000\000\021" # Uses: 3984
"\001m" # Uses: 3982
"\377\377\377\377\377\377\377(" # Uses: 3966
"\377\377\377\367" # Uses: 3719
"\017\000" # Uses: 3705
"ContentT|pe" # Uses: 3638
"NPKIs" # Uses: 3161
"\001\000\000\000\000\000\000\023" # Uses: 3149
"TUUUUUU\005" # Uses: 2900
"G\000\000\000\000\000\000\000" # Uses: 2817
"\032\000\000\000\000\000\000\000" # Uses: 2440
"\001\011" # Uses: 1970
"+\000\000\000\000\000\000\000" # Uses: 1974
"\003\000\000\000" # Uses: 2002
"\011\000\000\000\000\000\000\000" # Uses: 1855
"LimitedSubje" # Uses: 1368
"\000\000\000\000\000\000\000\001" # Uses: 538
###### End of recommended dictionary. ######
Done 21509247 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/crl_set -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/crl_set/ -max_total_time=120 /tmp/tmp.pCkj2eIXFJ corpus/crl_set`
```

## der_parser
command: cargo fuzz run -s none der_parser /tmp/tmp.QbdmeUnVee corpus/der_parser -- -max_total_time=120
exit: 0
seconds: 121
```
"\201\000" # Uses: 3143
"\010\000" # Uses: 3111
"\001\000\001\332" # Uses: 3149
"\003\000\000\000\000\000\000\000" # Uses: 3107
"\037\010\000\000" # Uses: 3046
"E\000\000\000\000\000\000\000" # Uses: 2982
"\031\000" # Uses: 3029
"\001\000\000\000\000\000\000_" # Uses: 2818
"#4\000\000" # Uses: 2854
"\000\000\000\000\000\000\000\012" # Uses: 2810
"\032\000\000\000\000\000\000\000" # Uses: 2730
"\376\320" # Uses: 2648
"\357\375\000\000" # Uses: 2556
"\000\000\000\000\000\000\000 " # Uses: 2557
"\001\000\005\377" # Uses: 2605
"\000\000\000\000\000\000\000\006" # Uses: 2435
"\001\000\375\320" # Uses: 2510
"\001\200" # Uses: 2596
"\374\000\000\000\000\000\000\000" # Uses: 2400
"\001\000\000\000\000\000\000/" # Uses: 2462
"\377\377\377\377\377\377\377\037" # Uses: 2328
"\377\377\377\377\377\377\377\007" # Uses: 2378
"02\000\000" # Uses: 2272
"\000\000\000\031" # Uses: 2373
"91\000\000" # Uses: 2331
"\201\000\000\000" # Uses: 2307
"\001\000\000\000\000\000\000\012" # Uses: 2197
"\315\001\000\000\000\000\000\000" # Uses: 2274
"\377\377/Z" # Uses: 2156
"\000\000\005\003" # Uses: 2301
"\001\00009" # Uses: 2284
"\012\000\000\000\000\000\000\000" # Uses: 2044
"\017\000\000\000\000\000\000\000" # Uses: 2079
"\377\377\377\377\377\377\002\357" # Uses: 2300
"\000\000\377\376" # Uses: 2120
"\000\000\000\000\000\000\000&" # Uses: 2104
"\377\377\377\377\377\377\377\001" # Uses: 2024
"\177\000\000\000" # Uses: 2143
"\202\000\000\000\000\000\000\000" # Uses: 1964
"6\000\000\000\000\000\000\000" # Uses: 2043
"\010\000\000\000\000\000\000\000" # Uses: 1926
"\377\377\377\023" # Uses: 2014
"\001\000\307\313" # Uses: 1899
"\000\000\000\000\000\000\000?" # Uses: 1852
"\022\000" # Uses: 1840
"!\000\000\000\000\000\000\000" # Uses: 1628
"\000\00048" # Uses: 1632
"K\000\000\000\000\000\000\000" # Uses: 1696
"\006\000\000\000\000\000\000\000" # Uses: 1733
"\001\015" # Uses: 1612
"\002\002" # Uses: 1617
"\000\000\000\000\000\000\000R" # Uses: 1532
"\021\000" # Uses: 1508
"\011\000\000\000" # Uses: 1548
"\3413" # Uses: 1520
"\021\000\000\000" # Uses: 1444
"\377\376" # Uses: 1484
"\377\377\377\377\377\377\000\003" # Uses: 1304
"\000\001\010\377" # Uses: 1236
"\001\000\000\005" # Uses: 1179
"\001\000\000\200" # Uses: 1152
"\001\003" # Uses: 1136
"#\010" # Uses: 1069
"\014\000\000\000\000\000\000\000" # Uses: 1076
"40" # Uses: 930
"\377\377\377\377\377\377\377\004" # Uses: 821
"\377\377\377\377\377\377\377@" # Uses: 776
"\026\000" # Uses: 750
"\000\000\000\000\000\000\000\002" # Uses: 650
"\377\377\377\377\377\377\377\014" # Uses: 551
"\320\375\000\000" # Uses: 498
"\020\000\000\000\000\000\000\000" # Uses: 411
"\001\000\000\000\000\000\000\005" # Uses: 349
"\377\377\374\360" # Uses: 228
"\320\244" # Uses: 154
"\277\000\000\016" # Uses: 103
"\017\001" # Uses: 84
"\000\007" # Uses: 61
###### End of recommended dictionary. ######
Done 4934344 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/der_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/der_parser/ -max_total_time=120 /tmp/tmp.QbdmeUnVee corpus/der_parser`
```

## dns_hosts_parse
command: cargo fuzz run -s none dns_hosts_parse /tmp/tmp.0HmnRmyPxH corpus/dns_hosts_parse -- -max_total_time=120
exit: 1
seconds: 51
```
#1761435	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 585 exec/s: 35228 rss: 42Mb L: 169/558 MS: 4 EraseBytes-EraseBytes-ChangeASCIIInt-InsertByte-
#1761451	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 585 exec/s: 35229 rss: 42Mb L: 160/558 MS: 1 EraseBytes-
#1762657	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35253 rss: 42Mb L: 228/558 MS: 1 EraseBytes-
#1763006	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35260 rss: 42Mb L: 482/558 MS: 4 ChangeBit-InsertByte-ChangeByte-EraseBytes-
#1763477	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35269 rss: 42Mb L: 154/558 MS: 1 EraseBytes-
#1763538	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35270 rss: 42Mb L: 18/558 MS: 1 EraseBytes-
#1763604	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35272 rss: 42Mb L: 22/558 MS: 1 EraseBytes-
#1763925	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35278 rss: 42Mb L: 131/558 MS: 1 EraseBytes-
#1764026	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35280 rss: 42Mb L: 50/558 MS: 1 EraseBytes-
#1764299	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35285 rss: 42Mb L: 265/558 MS: 3 ChangeBinInt-ChangeBinInt-EraseBytes-
#1764305	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35286 rss: 42Mb L: 112/558 MS: 1 EraseBytes-
#1764336	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35286 rss: 42Mb L: 53/558 MS: 1 EraseBytes-
#1764402	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35288 rss: 42Mb L: 77/558 MS: 1 EraseBytes-
#1764458	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35289 rss: 42Mb L: 8/558 MS: 1 EraseBytes-
#1764529	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35290 rss: 42Mb L: 400/558 MS: 1 EraseBytes-
#1764541	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35290 rss: 42Mb L: 77/558 MS: 2 InsertByte-EraseBytes-
#1764607	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35292 rss: 42Mb L: 138/558 MS: 1 EraseBytes-
#1764921	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35298 rss: 42Mb L: 75/558 MS: 4 InsertByte-ChangeByte-ChangeBinInt-EraseBytes-
#1765697	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35313 rss: 42Mb L: 87/558 MS: 1 EraseBytes-
#1765738	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35314 rss: 42Mb L: 28/558 MS: 1 EraseBytes-
#1765769	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35315 rss: 42Mb L: 17/558 MS: 1 EraseBytes-
#1765921	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35318 rss: 42Mb L: 30/558 MS: 2 ChangeASCIIInt-EraseBytes-
#1766072	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35321 rss: 42Mb L: 219/558 MS: 1 EraseBytes-
#1766108	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35322 rss: 42Mb L: 47/558 MS: 1 EraseBytes-
#1766289	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35325 rss: 42Mb L: 89/558 MS: 1 EraseBytes-
#1766426	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35328 rss: 42Mb L: 30/558 MS: 2 ChangeByte-EraseBytes-
#1766447	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35328 rss: 42Mb L: 2/558 MS: 1 EraseBytes-
#1766538	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35330 rss: 42Mb L: 124/558 MS: 1 EraseBytes-
#1766650	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35333 rss: 42Mb L: 41/558 MS: 2 CMP-EraseBytes- DE: "\001\000\000\000\000\000\000\030"-
#1766651	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35333 rss: 42Mb L: 53/558 MS: 1 EraseBytes-
#1767032	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35340 rss: 42Mb L: 22/558 MS: 1 EraseBytes-
#1767163	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35343 rss: 42Mb L: 31/558 MS: 1 EraseBytes-
#1767507	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35350 rss: 42Mb L: 79/558 MS: 4 CopyPart-InsertByte-ChangeBinInt-EraseBytes-
#1767613	REDUCE cov: 1867 ft: 12010 corp: 2676/322Kb lim: 594 exec/s: 35352 rss: 42Mb L: 75/558 MS: 1 EraseBytes-
#1767689	NEW    cov: 1867 ft: 12011 corp: 2677/322Kb lim: 594 exec/s: 35353 rss: 42Mb L: 575/575 MS: 1 CopyPart-
#1767715	REDUCE cov: 1867 ft: 12011 corp: 2677/322Kb lim: 594 exec/s: 35354 rss: 42Mb L: 24/575 MS: 1 EraseBytes-
#1767752	REDUCE cov: 1867 ft: 12011 corp: 2677/322Kb lim: 594 exec/s: 35355 rss: 42Mb L: 391/575 MS: 2 ChangeASCIIInt-EraseBytes-
#1767874	REDUCE cov: 1867 ft: 12011 corp: 2677/322Kb lim: 594 exec/s: 35357 rss: 42Mb L: 165/575 MS: 2 ShuffleBytes-EraseBytes-
#1768073	REDUCE cov: 1867 ft: 12012 corp: 2678/323Kb lim: 594 exec/s: 35361 rss: 42Mb L: 272/575 MS: 4 ChangeByte-InsertByte-ShuffleBytes-CopyPart-
#1768179	REDUCE cov: 1867 ft: 12013 corp: 2679/323Kb lim: 594 exec/s: 35363 rss: 42Mb L: 365/575 MS: 1 PersAutoDict- DE: "2048::A"-
#1768340	REDUCE cov: 1867 ft: 12013 corp: 2679/323Kb lim: 594 exec/s: 35366 rss: 42Mb L: 10/575 MS: 1 EraseBytes-
#1769061	REDUCE cov: 1867 ft: 12013 corp: 2679/323Kb lim: 594 exec/s: 35381 rss: 42Mb L: 3/575 MS: 1 EraseBytes-
#1769237	REDUCE cov: 1867 ft: 12013 corp: 2679/323Kb lim: 594 exec/s: 35384 rss: 42Mb L: 439/575 MS: 1 EraseBytes-
#1769258	NEW    cov: 1867 ft: 12014 corp: 2680/323Kb lim: 594 exec/s: 35385 rss: 42Mb L: 461/575 MS: 1 CopyPart-
#1769262	REDUCE cov: 1867 ft: 12014 corp: 2680/323Kb lim: 594 exec/s: 35385 rss: 42Mb L: 58/575 MS: 4 ShuffleBytes-ChangeASCIIInt-ChangeASCIIInt-EraseBytes-
#1769388	REDUCE cov: 1867 ft: 12014 corp: 2680/323Kb lim: 594 exec/s: 35387 rss: 42Mb L: 39/575 MS: 1 EraseBytes-
#1769414	REDUCE cov: 1867 ft: 12015 corp: 2681/324Kb lim: 594 exec/s: 35388 rss: 42Mb L: 320/575 MS: 1 CopyPart-
#1769500	NEW    cov: 1867 ft: 12018 corp: 2682/324Kb lim: 594 exec/s: 35390 rss: 42Mb L: 237/575 MS: 1 CopyPart-

thread '<unnamed>' (5250) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
==5250== ERROR: libFuzzer: deadly signal
NOTE: libFuzzer has rudimentary signal handlers.
      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
SUMMARY: libFuzzer: deadly signal
MS: 1 InsertRepeatedBytes-; base unit: d660b4df3d8aa3b0ede0a4850825f8cfa3b35adf
artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-90186f4df2df9c656047b05184f39f479ee290f6

────────────────────────────────────────────────────────────────────────────────

Failing input:

	artifacts/dns_hosts_parse/crash-90186f4df2df9c656047b05184f39f479ee290f6

Output of `std::fmt::Debug`:

	[44, 49, 50, 32, 102, 195, 179, 195, 179, 46, 116, 97, 46, 52, 46, 52, 32, 225, 0, 0, 0, 143, 46, 99, 32, 91, 39, 217, 158, 209, 151, 109, 97, 48, 44, 0, 143, 46, 99, 32, 91, 39, 217, 158, 48, 46, 49, 9, 255, 255, 255, 255, 255, 102, 101, 48, 48, 58, 58, 48, 255, 255, 17, 0, 223, 217, 158, 48, 46, 49, 9, 0, 216, 156, 48, 48, 109, 46, 46, 46, 46, 46, 46, 46, 46, 46, 120, 110, 45, 45, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 89, 47, 47, 104, 47, 42, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 73, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 37, 47, 47, 47, 47, 47, 47, 49, 110, 50, 45, 103, 119, 55, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 45, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 6, 47, 47, 73, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 49, 110, 50, 45, 103, 119, 55, 71, 71, 71, 122, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 99]

Reproduce with:

	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-90186f4df2df9c656047b05184f39f479ee290f6

Minimize test case with:

	cargo fuzz tmin --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-90186f4df2df9c656047b05184f39f479ee290f6

────────────────────────────────────────────────────────────────────────────────

Error: Fuzz target exited with exit status: 77
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_hosts_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/ -max_total_time=120 /tmp/tmp.0HmnRmyPxH corpus/dns_hosts_parse`
```
reasons:
```
15017-#1769414	REDUCE cov: 1867 ft: 12015 corp: 2681/324Kb lim: 594 exec/s: 35388 rss: 42Mb L: 320/575 MS: 1 CopyPart-
15018-#1769500	NEW    cov: 1867 ft: 12018 corp: 2682/324Kb lim: 594 exec/s: 35390 rss: 42Mb L: 237/575 MS: 1 CopyPart-
15019-
15020:thread '<unnamed>' (5250) panicked at /home/runner/work/APIClient/APIClient/host/net_stack/src/url/url_idna.rs:38:17:
15021-IDNToASCII of an ACE label decoding to more than 1000 code points: ICU accepts it and the idna crate refuses it; build UTS 46 label validation without idna's length limit
15022-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
15023-==5250== ERROR: libFuzzer: deadly signal
15024-NOTE: libFuzzer has rudimentary signal handlers.
15025-      Combine libFuzzer with AddressSanitizer or similar for better crash reports.
15026-SUMMARY: libFuzzer: deadly signal
15027-MS: 1 InsertRepeatedBytes-; base unit: d660b4df3d8aa3b0ede0a4850825f8cfa3b35adf
15028-artifact_prefix='/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/'; Test unit written to /home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_hosts_parse/crash-90186f4df2df9c656047b05184f39f479ee290f6
15029-
15030-────────────────────────────────────────────────────────────────────────────────
15031-
15032-Failing input:
15033-
15034-	artifacts/dns_hosts_parse/crash-90186f4df2df9c656047b05184f39f479ee290f6
15035-
15036-Output of `std::fmt::Debug`:
15037-
15038-	[44, 49, 50, 32, 102, 195, 179, 195, 179, 46, 116, 97, 46, 52, 46, 52, 32, 225, 0, 0, 0, 143, 46, 99, 32, 91, 39, 217, 158, 209, 151, 109, 97, 48, 44, 0, 143, 46, 99, 32, 91, 39, 217, 158, 48, 46, 49, 9, 255, 255, 255, 255, 255, 102, 101, 48, 48, 58, 58, 48, 255, 255, 17, 0, 223, 217, 158, 48, 46, 49, 9, 0, 216, 156, 48, 48, 109, 46, 46, 46, 46, 46, 46, 46, 46, 46, 120, 110, 45, 45, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 89, 47, 47, 104, 47, 42, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 73, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 47, 47, 47, 47, 37, 47, 47, 47, 47, 47, 47, 49, 110, 50, 45, 103, 119, 55, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 45, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 6, 47, 47, 73, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 49, 110, 50, 45, 103, 119, 55, 71, 71, 71, 122, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 71, 99]
15039-
15040-Reproduce with:
15041-
15042-	cargo fuzz run --sanitizer=none dns_hosts_parse artifacts/dns_hosts_parse/crash-90186f4df2df9c656047b05184f39f479ee290f6
15043-
15044-Minimize test case with:
15045-
```

## dns_query_parse
command: cargo fuzz run -s none dns_query_parse /tmp/tmp.IIdpeWfLMA corpus/dns_query_parse -- -max_total_time=120
exit: 0
seconds: 122
```
#6364	NEW    cov: 44 ft: 58 corp: 21/389b lim: 60 exec/s: 0 rss: 43Mb L: 54/54 MS: 1 InsertRepeatedBytes-
#6482	REDUCE cov: 44 ft: 58 corp: 21/386b lim: 60 exec/s: 0 rss: 43Mb L: 17/54 MS: 3 CrossOver-EraseBytes-InsertByte-
#6632	REDUCE cov: 44 ft: 58 corp: 21/381b lim: 60 exec/s: 0 rss: 43Mb L: 49/51 MS: 5 CrossOver-InsertRepeatedBytes-CopyPart-ChangeByte-EraseBytes-
#6760	REDUCE cov: 44 ft: 58 corp: 21/374b lim: 60 exec/s: 0 rss: 43Mb L: 42/51 MS: 3 CopyPart-ChangeASCIIInt-EraseBytes-
#7828	REDUCE cov: 44 ft: 58 corp: 21/373b lim: 65 exec/s: 0 rss: 43Mb L: 16/51 MS: 3 CrossOver-CopyPart-EraseBytes-
#8145	REDUCE cov: 44 ft: 59 corp: 22/428b lim: 65 exec/s: 0 rss: 43Mb L: 55/55 MS: 2 ChangeByte-CopyPart-
#8476	NEW    cov: 44 ft: 61 corp: 23/482b lim: 65 exec/s: 0 rss: 43Mb L: 54/55 MS: 1 EraseBytes-
#11182	REDUCE cov: 44 ft: 61 corp: 23/479b lim: 89 exec/s: 0 rss: 43Mb L: 52/54 MS: 1 EraseBytes-
#13224	REDUCE cov: 44 ft: 61 corp: 23/478b lim: 107 exec/s: 0 rss: 43Mb L: 51/54 MS: 2 ChangeBinInt-EraseBytes-
#15337	REDUCE cov: 44 ft: 61 corp: 23/470b lim: 125 exec/s: 0 rss: 43Mb L: 21/54 MS: 3 EraseBytes-ChangeBit-ChangeBinInt-
#16908	REDUCE cov: 44 ft: 61 corp: 23/468b lim: 138 exec/s: 0 rss: 43Mb L: 26/54 MS: 1 EraseBytes-
#17009	REDUCE cov: 44 ft: 61 corp: 23/464b lim: 138 exec/s: 0 rss: 43Mb L: 17/54 MS: 1 EraseBytes-
#17095	REDUCE cov: 44 ft: 61 corp: 23/462b lim: 138 exec/s: 0 rss: 43Mb L: 49/54 MS: 1 EraseBytes-
#18710	REDUCE cov: 44 ft: 61 corp: 23/461b lim: 152 exec/s: 0 rss: 43Mb L: 41/54 MS: 5 ChangeBinInt-ChangeBit-ChangeBinInt-ChangeBinInt-EraseBytes-
#19291	REDUCE cov: 44 ft: 61 corp: 23/460b lim: 152 exec/s: 0 rss: 43Mb L: 14/54 MS: 1 EraseBytes-
#20792	REDUCE cov: 44 ft: 61 corp: 23/459b lim: 166 exec/s: 0 rss: 43Mb L: 13/54 MS: 1 EraseBytes-
#23698	REDUCE cov: 44 ft: 61 corp: 23/453b lim: 194 exec/s: 0 rss: 43Mb L: 35/54 MS: 1 EraseBytes-
#24000	REDUCE cov: 44 ft: 61 corp: 23/450b lim: 194 exec/s: 0 rss: 43Mb L: 32/54 MS: 2 ChangeByte-EraseBytes-
#24046	REDUCE cov: 44 ft: 61 corp: 23/449b lim: 194 exec/s: 0 rss: 43Mb L: 16/54 MS: 1 EraseBytes-
#25634	REDUCE cov: 44 ft: 61 corp: 23/448b lim: 208 exec/s: 0 rss: 43Mb L: 25/54 MS: 3 ShuffleBytes-EraseBytes-CrossOver-
#26141	REDUCE cov: 44 ft: 61 corp: 23/444b lim: 208 exec/s: 0 rss: 43Mb L: 21/54 MS: 2 ShuffleBytes-EraseBytes-
#26862	NEW    cov: 44 ft: 64 corp: 24/618b lim: 215 exec/s: 0 rss: 43Mb L: 174/174 MS: 1 InsertRepeatedBytes-
#26948	REDUCE cov: 44 ft: 64 corp: 24/616b lim: 215 exec/s: 0 rss: 43Mb L: 172/172 MS: 1 EraseBytes-
#28249	REDUCE cov: 44 ft: 64 corp: 24/605b lim: 222 exec/s: 0 rss: 43Mb L: 161/161 MS: 1 EraseBytes-
#29695	REDUCE cov: 44 ft: 64 corp: 24/587b lim: 236 exec/s: 0 rss: 43Mb L: 143/143 MS: 1 EraseBytes-
#29962	REDUCE cov: 44 ft: 64 corp: 24/578b lim: 236 exec/s: 0 rss: 43Mb L: 134/134 MS: 2 CMP-CrossOver- DE: "\001\000"-
#30091	REDUCE cov: 44 ft: 64 corp: 24/560b lim: 236 exec/s: 0 rss: 43Mb L: 116/116 MS: 4 InsertByte-InsertByte-EraseBytes-CopyPart-
#31230	REDUCE cov: 44 ft: 64 corp: 24/559b lim: 243 exec/s: 0 rss: 43Mb L: 15/116 MS: 4 ChangeBinInt-ShuffleBytes-EraseBytes-InsertByte-
#31396	REDUCE cov: 44 ft: 64 corp: 24/557b lim: 243 exec/s: 0 rss: 43Mb L: 19/116 MS: 1 EraseBytes-
#32202	REDUCE cov: 44 ft: 64 corp: 24/555b lim: 250 exec/s: 0 rss: 43Mb L: 13/116 MS: 1 EraseBytes-
#34394	REDUCE cov: 44 ft: 64 corp: 24/551b lim: 265 exec/s: 0 rss: 43Mb L: 112/112 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#44397	REDUCE cov: 44 ft: 64 corp: 24/549b lim: 361 exec/s: 0 rss: 43Mb L: 17/112 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#46784	REDUCE cov: 44 ft: 64 corp: 24/548b lim: 377 exec/s: 0 rss: 43Mb L: 15/112 MS: 2 EraseBytes-InsertByte-
#55170	REDUCE cov: 44 ft: 64 corp: 24/542b lim: 457 exec/s: 0 rss: 43Mb L: 48/112 MS: 1 EraseBytes-
#60848	REDUCE cov: 44 ft: 64 corp: 24/541b lim: 513 exec/s: 0 rss: 43Mb L: 48/112 MS: 3 ChangeASCIIInt-CopyPart-EraseBytes-
#65938	REDUCE cov: 44 ft: 64 corp: 24/537b lim: 558 exec/s: 0 rss: 43Mb L: 108/108 MS: 5 ChangeASCIIInt-EraseBytes-CopyPart-PersAutoDict-InsertByte- DE: "\001\000"-
#66917	REDUCE cov: 44 ft: 64 corp: 24/536b lim: 567 exec/s: 0 rss: 43Mb L: 47/108 MS: 4 ChangeBit-ChangeASCIIInt-EraseBytes-InsertByte-
#68283	REDUCE cov: 44 ft: 64 corp: 24/534b lim: 576 exec/s: 0 rss: 43Mb L: 30/108 MS: 1 EraseBytes-
#75782	REDUCE cov: 44 ft: 64 corp: 24/524b lim: 648 exec/s: 0 rss: 43Mb L: 19/108 MS: 4 PersAutoDict-ShuffleBytes-EraseBytes-CrossOver- DE: "\001\000"-
#80626	REDUCE cov: 44 ft: 64 corp: 24/502b lim: 693 exec/s: 0 rss: 43Mb L: 29/108 MS: 4 ChangeBit-CMP-EraseBytes-CrossOver- DE: "\000\000\000\000"-
#111272	REDUCE cov: 44 ft: 64 corp: 24/501b lim: 990 exec/s: 0 rss: 43Mb L: 46/108 MS: 1 EraseBytes-
#122927	REDUCE cov: 44 ft: 64 corp: 24/498b lim: 1096 exec/s: 0 rss: 43Mb L: 15/108 MS: 5 ChangeByte-CopyPart-ShuffleBytes-ChangeBit-EraseBytes-
#125526	REDUCE cov: 44 ft: 64 corp: 24/496b lim: 1116 exec/s: 0 rss: 43Mb L: 106/106 MS: 4 ShuffleBytes-EraseBytes-ChangeBit-EraseBytes-
#131289	REDUCE cov: 44 ft: 64 corp: 24/494b lim: 1166 exec/s: 0 rss: 43Mb L: 27/106 MS: 3 EraseBytes-ChangeByte-PersAutoDict- DE: "\001\000"-
#154386	REDUCE cov: 44 ft: 64 corp: 24/492b lim: 1386 exec/s: 0 rss: 43Mb L: 44/106 MS: 2 ChangeBinInt-EraseBytes-
#161494	REDUCE cov: 44 ft: 64 corp: 24/490b lim: 1456 exec/s: 0 rss: 43Mb L: 46/106 MS: 3 ChangeASCIIInt-EraseBytes-InsertByte-
#171672	REDUCE cov: 44 ft: 64 corp: 24/488b lim: 1556 exec/s: 0 rss: 43Mb L: 25/106 MS: 3 CopyPart-EraseBytes-CrossOver-
#174043	REDUCE cov: 44 ft: 64 corp: 24/487b lim: 1576 exec/s: 0 rss: 43Mb L: 24/106 MS: 1 EraseBytes-
#178174	REDUCE cov: 44 ft: 64 corp: 24/486b lim: 1616 exec/s: 0 rss: 43Mb L: 23/106 MS: 1 EraseBytes-
#179732	REDUCE cov: 44 ft: 64 corp: 24/484b lim: 1626 exec/s: 0 rss: 43Mb L: 21/106 MS: 3 CopyPart-ChangeByte-EraseBytes-
#184018	REDUCE cov: 44 ft: 64 corp: 24/483b lim: 1666 exec/s: 0 rss: 43Mb L: 45/106 MS: 1 EraseBytes-
#231899	REDUCE cov: 44 ft: 64 corp: 24/482b lim: 2133 exec/s: 0 rss: 43Mb L: 29/106 MS: 1 EraseBytes-
#247975	REDUCE cov: 44 ft: 64 corp: 24/481b lim: 2287 exec/s: 0 rss: 43Mb L: 105/105 MS: 1 EraseBytes-
#253553	REDUCE cov: 44 ft: 64 corp: 24/479b lim: 2342 exec/s: 0 rss: 43Mb L: 103/103 MS: 3 PersAutoDict-ChangeByte-EraseBytes- DE: "\001\000"-
#308212	REDUCE cov: 44 ft: 64 corp: 24/477b lim: 2881 exec/s: 0 rss: 43Mb L: 101/101 MS: 4 ChangeByte-EraseBytes-InsertByte-ChangeBit-
#370300	REDUCE cov: 44 ft: 64 corp: 24/476b lim: 3497 exec/s: 0 rss: 43Mb L: 14/101 MS: 3 ChangeBit-EraseBytes-PersAutoDict- DE: "\001\000"-
#455627	REDUCE cov: 44 ft: 64 corp: 24/475b lim: 4096 exec/s: 0 rss: 43Mb L: 43/101 MS: 2 CopyPart-EraseBytes-
#631441	REDUCE cov: 44 ft: 64 corp: 24/469b lim: 4096 exec/s: 0 rss: 43Mb L: 95/95 MS: 4 CopyPart-ChangeByte-ChangeASCIIInt-EraseBytes-
#747819	REDUCE cov: 44 ft: 64 corp: 24/461b lim: 4096 exec/s: 0 rss: 43Mb L: 87/87 MS: 3 CopyPart-CopyPart-EraseBytes-
#762166	REDUCE cov: 44 ft: 64 corp: 24/457b lim: 4096 exec/s: 0 rss: 43Mb L: 29/87 MS: 2 EraseBytes-CopyPart-
#790957	REDUCE cov: 44 ft: 64 corp: 24/455b lim: 4096 exec/s: 0 rss: 43Mb L: 85/85 MS: 1 EraseBytes-
#816992	REDUCE cov: 44 ft: 64 corp: 24/453b lim: 4096 exec/s: 0 rss: 43Mb L: 27/85 MS: 5 PersAutoDict-CopyPart-EraseBytes-ChangeBinInt-CrossOver- DE: "\001\000"-
#898870	REDUCE cov: 44 ft: 64 corp: 24/451b lim: 4096 exec/s: 0 rss: 43Mb L: 83/83 MS: 3 ChangeBit-CrossOver-EraseBytes-
#947431	REDUCE cov: 44 ft: 64 corp: 24/448b lim: 4096 exec/s: 0 rss: 43Mb L: 80/80 MS: 1 EraseBytes-
#1136148	REDUCE cov: 44 ft: 64 corp: 24/446b lim: 4096 exec/s: 0 rss: 43Mb L: 25/80 MS: 2 PersAutoDict-EraseBytes- DE: "\001\000"-
#1677507	REDUCE cov: 44 ft: 64 corp: 24/444b lim: 4096 exec/s: 0 rss: 43Mb L: 78/78 MS: 4 ShuffleBytes-CopyPart-EraseBytes-CMP- DE: "\001\000"-
#1735147	REDUCE cov: 44 ft: 64 corp: 24/442b lim: 4096 exec/s: 0 rss: 43Mb L: 23/78 MS: 5 ChangeBit-ChangeBit-EraseBytes-CrossOver-InsertByte-
#2665528	REDUCE cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 2665528 rss: 43Mb L: 77/77 MS: 2 ChangeBinInt-EraseBytes-
#4194304	pulse  cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 2097152 rss: 43Mb
#8388608	pulse  cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 2097152 rss: 43Mb
#16777216	pulse  cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 2097152 rss: 43Mb
#33554432	pulse  cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 1973790 rss: 43Mb
#67108864	pulse  cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 1973790 rss: 43Mb
#134217728	pulse  cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 1917396 rss: 43Mb
#231587408	DONE   cov: 44 ft: 64 corp: 24/441b lim: 4096 exec/s: 1913945 rss: 43Mb
###### Recommended dictionary. ######
"\001\000" # Uses: 10776791
"\000\000\000\000" # Uses: 10609930
###### End of recommended dictionary. ######
Done 231587408 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_query_parse -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_query_parse/ -max_total_time=120 /tmp/tmp.IIdpeWfLMA corpus/dns_query_parse`
```

## dns_response
command: cargo fuzz run -s none dns_response /tmp/tmp.2EmyGoF3fY corpus/dns_response -- -max_total_time=120
exit: 0
seconds: 121
```
#39352917	REDUCE cov: 247 ft: 660 corp: 117/8899b lim: 4096 exec/s: 336349 rss: 42Mb L: 7/366 MS: 4 EraseBytes-ShuffleBytes-EraseBytes-EraseBytes-
#39481183	REDUCE cov: 247 ft: 660 corp: 117/8897b lim: 4096 exec/s: 334586 rss: 42Mb L: 125/366 MS: 1 EraseBytes-
#39840036	REDUCE cov: 247 ft: 660 corp: 117/8896b lim: 4096 exec/s: 334790 rss: 42Mb L: 6/366 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#40235445	REDUCE cov: 247 ft: 660 corp: 117/8884b lim: 4096 exec/s: 335295 rss: 42Mb L: 182/366 MS: 4 PersAutoDict-CrossOver-EraseBytes-InsertRepeatedBytes- DE: "l\000"-
#40311121	REDUCE cov: 247 ft: 660 corp: 117/8882b lim: 4096 exec/s: 335926 rss: 42Mb L: 123/366 MS: 1 EraseBytes-
#40471331	DONE   cov: 247 ft: 660 corp: 117/8882b lim: 4096 exec/s: 334473 rss: 42Mb
###### Recommended dictionary. ######
"\376\377\377\377\377\377\377\375" # Uses: 57305
"\006\000\000\000\000\000\000\000" # Uses: 57136
"\001\000\000\000" # Uses: 57175
"\001\000\000\000\000\000\000\000" # Uses: 57001
"\001\000" # Uses: 57661
"\377\377\377\377\377\377\377\000" # Uses: 57280
"\000\000\000\222" # Uses: 57375
"\001\000\000\374" # Uses: 56950
"\375\000\000\000\000\000\000\000" # Uses: 57328
"\377\377\377\377\377\377\377\003" # Uses: 57363
"\000\000\000\000\000\000\000\013" # Uses: 56706
"\001\000\0006" # Uses: 56828
"\3775" # Uses: 57454
"\015\000\000\000\000\000\000\000" # Uses: 56771
"\016\000\000\000" # Uses: 57009
"\000\000\000\000\000\000\000\001" # Uses: 57057
"\222\377\377\377" # Uses: 57368
"\001\000\000\000\000\001J\323" # Uses: 57035
"\000\000" # Uses: 57047
"\001\000\000\000\000\000J}" # Uses: 56520
"\001v" # Uses: 57265
"\011\000\000\000\000\000\000\000" # Uses: 56658
"\001\000\000\000\000\000\000\002" # Uses: 56966
"\003ww\001\000\000\000\000\001" # Uses: 56836
"\377)" # Uses: 57070
"\231\377\377\377" # Uses: 56753
"\005\000\000\000" # Uses: 57090
"\003www\006goog" # Uses: 56744
"\001\000\000\000\000\000\0000" # Uses: 56872
")\000" # Uses: 56660
"\000\000\000\000" # Uses: 56229
"\000\000\034\000\001" # Uses: 56602
"u\000\000\000" # Uses: 56269
"\000\000\000\000\000\000\000\014" # Uses: 56670
"\006\000\000\000" # Uses: 56220
"\013\000\000\000\000\000\000\000" # Uses: 56062
"\223\377\377\377" # Uses: 56595
"\376\377\377\255" # Uses: 56349
"\003www\006googlm\003com\000\000\001\000\001" # Uses: 55144
"\000\000\000\000\000\000\000\027" # Uses: 56342
"\003www\006goo\000T\000\000\201\200\000\001" # Uses: 56073
"\376\377\377\377\377\377\377\377" # Uses: 56066
"\001i" # Uses: 55730
"\000\000\000?" # Uses: 55832
"\374\377\377\377\377\377\377\377" # Uses: 55539
"$name\004test\000\000\034\000\001" # Uses: 55439
"\003www\006google\003com\000\000\001\000\001" # Uses: 54880
"\000\000\000\000\000\000\000\000" # Uses: 55050
"\001\000\000v" # Uses: 55276
"\377\377" # Uses: 55352
"\377\377\377\377\377\377\377\011" # Uses: 55287
"\377\011" # Uses: 54848
"\000\000\014\000\001" # Uses: 54774
"\000\000\000\362" # Uses: 54659
"(\000\000\000\000\000\000\000" # Uses: 53626
"\003\000T\000\000\201\200\000\001" # Uses: 53205
"l\000" # Uses: 53225
"\221\000\000\000\000\000\000\000" # Uses: 52856
"\001\000\000." # Uses: 52323
"\002\000" # Uses: 52593
"\377\377\377\377\377\377\377/" # Uses: 47928
"\000\000\000\224" # Uses: 42946
"\000\000\000\000\000\000\000\030" # Uses: 42693
"#\000\000\000\000\000\000\000" # Uses: 40481
"\003www\006google\003coe\003com\000\000\001\000\001" # Uses: 35322
"A\000\000\000\000\000\000\000" # Uses: 31742
"\003www\006goog\000\000\003com\000\000\001\000\001" # Uses: 31285
"\003www\006goog\003www\006google" # Uses: 25970
"\003\000\000\000" # Uses: 19032
"\232\377\377\377" # Uses: 17344
"\215;\001\000\000\000\000\000" # Uses: 1852
###### End of recommended dictionary. ######
Done 40471331 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/dns_response -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/dns_response/ -max_total_time=120 /tmp/tmp.2EmyGoF3fY corpus/dns_response`
```

## extended_key_usage
command: cargo fuzz run -s none extended_key_usage /tmp/tmp.HBLoOwRqqr corpus/extended_key_usage -- -max_total_time=120
exit: 0
seconds: 121
```
#5638321	REDUCE cov: 101 ft: 301 corp: 63/1977b lim: 4096 exec/s: 1409580 rss: 43Mb L: 18/132 MS: 1 EraseBytes-
#6757992	NEW    cov: 101 ft: 305 corp: 64/2105b lim: 4096 exec/s: 1351598 rss: 43Mb L: 128/132 MS: 1 CopyPart-
#7280629	REDUCE cov: 101 ft: 305 corp: 64/2104b lim: 4096 exec/s: 1213438 rss: 43Mb L: 39/132 MS: 2 ChangeBit-EraseBytes-
#7526222	REDUCE cov: 101 ft: 305 corp: 64/2103b lim: 4096 exec/s: 1254370 rss: 43Mb L: 23/132 MS: 3 ShuffleBytes-CrossOver-EraseBytes-
#7529513	REDUCE cov: 101 ft: 305 corp: 64/2098b lim: 4096 exec/s: 1254918 rss: 43Mb L: 18/132 MS: 1 EraseBytes-
#8388608	pulse  cov: 101 ft: 305 corp: 64/2098b lim: 4096 exec/s: 1198372 rss: 43Mb
#9908354	NEW    cov: 101 ft: 307 corp: 65/2226b lim: 4096 exec/s: 1238544 rss: 43Mb L: 128/132 MS: 1 CrossOver-
#10639515	NEW    cov: 101 ft: 314 corp: 66/2354b lim: 4096 exec/s: 1182168 rss: 43Mb L: 128/132 MS: 1 ChangeBit-
#12228363	REDUCE cov: 101 ft: 314 corp: 66/2344b lim: 4096 exec/s: 1222836 rss: 43Mb L: 13/132 MS: 3 ChangeByte-EraseBytes-CrossOver-
#12382435	REDUCE cov: 101 ft: 314 corp: 66/2343b lim: 4096 exec/s: 1238243 rss: 43Mb L: 12/132 MS: 2 CMP-EraseBytes- DE: "\377\377"-
#12679703	REDUCE cov: 101 ft: 314 corp: 66/2339b lim: 4096 exec/s: 1267970 rss: 43Mb L: 10/132 MS: 3 ShuffleBytes-EraseBytes-CMP- DE: "\000\000\000\000"-
#12805485	REDUCE cov: 101 ft: 314 corp: 66/2337b lim: 4096 exec/s: 1280548 rss: 43Mb L: 22/132 MS: 2 ChangeBinInt-EraseBytes-
#12847608	REDUCE cov: 101 ft: 314 corp: 66/2336b lim: 4096 exec/s: 1167964 rss: 43Mb L: 9/132 MS: 2 CopyPart-EraseBytes-
#13021764	REDUCE cov: 101 ft: 314 corp: 66/2335b lim: 4096 exec/s: 1183796 rss: 43Mb L: 11/132 MS: 1 EraseBytes-
#13050946	REDUCE cov: 101 ft: 314 corp: 66/2333b lim: 4096 exec/s: 1186449 rss: 43Mb L: 9/132 MS: 2 ChangeBit-EraseBytes-
#13281929	REDUCE cov: 101 ft: 314 corp: 66/2332b lim: 4096 exec/s: 1207448 rss: 43Mb L: 8/132 MS: 3 EraseBytes-ShuffleBytes-InsertByte-
#13392741	REDUCE cov: 101 ft: 314 corp: 66/2330b lim: 4096 exec/s: 1217521 rss: 43Mb L: 16/132 MS: 2 ChangeBinInt-EraseBytes-
#14861408	REDUCE cov: 101 ft: 314 corp: 66/2327b lim: 4096 exec/s: 1238450 rss: 43Mb L: 15/132 MS: 4 ShuffleBytes-EraseBytes-CopyPart-ChangeBinInt-
#15349357	REDUCE cov: 101 ft: 314 corp: 66/2326b lim: 4096 exec/s: 1180719 rss: 43Mb L: 17/132 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#15554832	REDUCE cov: 101 ft: 314 corp: 66/2324b lim: 4096 exec/s: 1196525 rss: 43Mb L: 13/132 MS: 5 EraseBytes-ShuffleBytes-ChangeByte-CrossOver-CrossOver-
#15557554	REDUCE cov: 101 ft: 314 corp: 66/2323b lim: 4096 exec/s: 1196734 rss: 43Mb L: 12/132 MS: 2 ChangeBinInt-EraseBytes-
#15562205	REDUCE cov: 101 ft: 314 corp: 66/2321b lim: 4096 exec/s: 1197092 rss: 43Mb L: 10/132 MS: 1 EraseBytes-
#15571077	REDUCE cov: 101 ft: 314 corp: 66/2320b lim: 4096 exec/s: 1197775 rss: 43Mb L: 9/132 MS: 2 ChangeByte-EraseBytes-
#15577976	REDUCE cov: 101 ft: 314 corp: 66/2319b lim: 4096 exec/s: 1198305 rss: 43Mb L: 8/132 MS: 4 EraseBytes-PersAutoDict-ChangeBit-CrossOver- DE: "\001\010"-
#16777216	pulse  cov: 101 ft: 314 corp: 66/2319b lim: 4096 exec/s: 1198372 rss: 43Mb
#18429389	REDUCE cov: 101 ft: 314 corp: 66/2317b lim: 4096 exec/s: 1228625 rss: 43Mb L: 6/132 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#19501301	REDUCE cov: 101 ft: 314 corp: 66/2315b lim: 4096 exec/s: 1218831 rss: 43Mb L: 7/132 MS: 2 ChangeBinInt-EraseBytes-
#22380596	REDUCE cov: 101 ft: 314 corp: 66/2314b lim: 4096 exec/s: 1177926 rss: 43Mb L: 17/132 MS: 5 CMP-CrossOver-CrossOver-CrossOver-EraseBytes- DE: "\001\000\000\000\000\000\000\012"-
#22386112	REDUCE cov: 101 ft: 314 corp: 66/2313b lim: 4096 exec/s: 1178216 rss: 43Mb L: 16/132 MS: 1 EraseBytes-
#23009290	REDUCE cov: 101 ft: 314 corp: 66/2312b lim: 4096 exec/s: 1211015 rss: 43Mb L: 15/132 MS: 3 ChangeBit-CrossOver-EraseBytes-
#23009553	REDUCE cov: 101 ft: 314 corp: 66/2311b lim: 4096 exec/s: 1211029 rss: 43Mb L: 14/132 MS: 3 CopyPart-InsertByte-EraseBytes-
#23934451	REDUCE cov: 101 ft: 314 corp: 66/2310b lim: 4096 exec/s: 1196722 rss: 43Mb L: 16/132 MS: 3 ChangeBit-ShuffleBytes-EraseBytes-
#27389925	REDUCE cov: 101 ft: 314 corp: 66/2309b lim: 4096 exec/s: 1190866 rss: 43Mb L: 15/132 MS: 4 ChangeBinInt-ChangeBinInt-CopyPart-EraseBytes-
#27725042	REDUCE cov: 101 ft: 314 corp: 66/2307b lim: 4096 exec/s: 1205436 rss: 43Mb L: 22/132 MS: 2 EraseBytes-ChangeBit-
#27798533	REDUCE cov: 101 ft: 314 corp: 66/2306b lim: 4096 exec/s: 1158272 rss: 43Mb L: 14/132 MS: 1 EraseBytes-
#28163652	REDUCE cov: 101 ft: 314 corp: 66/2303b lim: 4096 exec/s: 1173485 rss: 43Mb L: 11/132 MS: 4 ChangeBit-EraseBytes-ChangeBit-CrossOver-
#28384550	REDUCE cov: 101 ft: 314 corp: 66/2299b lim: 4096 exec/s: 1182689 rss: 43Mb L: 18/132 MS: 3 EraseBytes-CrossOver-CMP- DE: "\000\000\000\000\000\000\000\022"-
#28390841	REDUCE cov: 101 ft: 314 corp: 66/2296b lim: 4096 exec/s: 1182951 rss: 43Mb L: 15/132 MS: 1 EraseBytes-
#28395428	REDUCE cov: 101 ft: 314 corp: 66/2295b lim: 4096 exec/s: 1183142 rss: 43Mb L: 14/132 MS: 2 ChangeBinInt-EraseBytes-
#28473260	REDUCE cov: 101 ft: 314 corp: 66/2292b lim: 4096 exec/s: 1186385 rss: 43Mb L: 11/132 MS: 2 ChangeBit-EraseBytes-
#28509302	REDUCE cov: 101 ft: 314 corp: 66/2291b lim: 4096 exec/s: 1187887 rss: 43Mb L: 10/132 MS: 2 EraseBytes-CrossOver-
#29188881	REDUCE cov: 101 ft: 314 corp: 66/2290b lim: 4096 exec/s: 1167555 rss: 43Mb L: 10/132 MS: 4 EraseBytes-ChangeBinInt-ChangeBit-InsertByte-
#33554432	pulse  cov: 101 ft: 314 corp: 66/2290b lim: 4096 exec/s: 1157049 rss: 43Mb
#42444798	REDUCE cov: 101 ft: 314 corp: 66/2289b lim: 4096 exec/s: 1179022 rss: 43Mb L: 7/132 MS: 2 EraseBytes-ChangeBit-
#42661530	REDUCE cov: 101 ft: 314 corp: 66/2288b lim: 4096 exec/s: 1185042 rss: 43Mb L: 6/132 MS: 2 ShuffleBytes-EraseBytes-
#47976314	REDUCE cov: 101 ft: 314 corp: 66/2287b lim: 4096 exec/s: 1170154 rss: 43Mb L: 20/132 MS: 4 ChangeBinInt-EraseBytes-CrossOver-ChangeBinInt-
#48825152	REDUCE cov: 101 ft: 314 corp: 66/2285b lim: 4096 exec/s: 1162503 rss: 43Mb L: 5/132 MS: 3 ChangeBit-EraseBytes-CrossOver-
#66626390	REDUCE cov: 101 ft: 314 corp: 66/2283b lim: 4096 exec/s: 1148730 rss: 43Mb L: 75/132 MS: 3 CrossOver-EraseBytes-ChangeByte-
#67108864	pulse  cov: 101 ft: 314 corp: 66/2283b lim: 4096 exec/s: 1157049 rss: 43Mb
#68325957	REDUCE cov: 101 ft: 314 corp: 66/2281b lim: 4096 exec/s: 1158067 rss: 43Mb L: 126/132 MS: 2 EraseBytes-ChangeBit-
#68356703	REDUCE cov: 101 ft: 314 corp: 66/2279b lim: 4096 exec/s: 1158588 rss: 43Mb L: 124/132 MS: 1 EraseBytes-
#68750932	REDUCE cov: 101 ft: 314 corp: 66/2277b lim: 4096 exec/s: 1145848 rss: 43Mb L: 75/132 MS: 4 EraseBytes-CMP-InsertByte-ChangeBit- DE: "\033\000\000\000"-
#69116139	NEW    cov: 101 ft: 315 corp: 67/2405b lim: 4096 exec/s: 1151935 rss: 43Mb L: 128/132 MS: 2 ChangeBinInt-CopyPart-
#69832567	REDUCE cov: 101 ft: 315 corp: 67/2403b lim: 4096 exec/s: 1163876 rss: 43Mb L: 4/132 MS: 3 ChangeBinInt-ChangeBit-EraseBytes-
#79835994	REDUCE cov: 101 ft: 315 corp: 67/2401b lim: 4096 exec/s: 1157043 rss: 43Mb L: 20/132 MS: 2 EraseBytes-ChangeBinInt-
#104176889	REDUCE cov: 101 ft: 315 corp: 67/2400b lim: 4096 exec/s: 1144800 rss: 43Mb L: 9/132 MS: 5 CopyPart-EraseBytes-ShuffleBytes-EraseBytes-ChangeBinInt-
#126903481	REDUCE cov: 101 ft: 315 corp: 67/2392b lim: 4096 exec/s: 1143274 rss: 43Mb L: 69/132 MS: 2 EraseBytes-ChangeBit-
#134217728	pulse  cov: 101 ft: 315 corp: 67/2392b lim: 4096 exec/s: 1147160 rss: 43Mb
#137873591	DONE   cov: 101 ft: 315 corp: 67/2392b lim: 4096 exec/s: 1139451 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000\000\000\000\007" # Uses: 760658
"!\000\000\013" # Uses: 767132
"\001\010" # Uses: 767888
" \000\000\020" # Uses: 766953
"\000\000\000\000" # Uses: 766051
"\006\000\000@" # Uses: 767069
"\001\000\000\000\000\000\000\005" # Uses: 758800
"\000\000\000\031" # Uses: 765200
"\377\377\377\377\377\377\377\001" # Uses: 759922
"q\000\000\000\000\000\000\000" # Uses: 757573
"\377\377\377\377\377\377\377\377" # Uses: 759584
"\377\377\377\377\377\377\377\015" # Uses: 758157
"\001\000\000\000\000\000\000\004" # Uses: 755538
"\377\377\377\377\377\377\377\006" # Uses: 736732
"\377\377" # Uses: 682654
"\001\000\000\000\000\000\000\012" # Uses: 612021
"\000\000\000\000\000\000\000\022" # Uses: 577622
"\033\000\000\000" # Uses: 361596
###### End of recommended dictionary. ######
Done 137873591 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/extended_key_usage -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/extended_key_usage/ -max_total_time=120 /tmp/tmp.HBLoOwRqqr corpus/extended_key_usage`
```

## hpack_decoder
command: cargo fuzz run -s none hpack_decoder /tmp/tmp.IWGshC4G1n corpus/hpack_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\004\000\000\000\000\000\000\000" # Uses: 986
"\001\001\000\000" # Uses: 945
"\001\000\000\000\000\000\000\014" # Uses: 969
"\376\000\000\000" # Uses: 999
"\007\000\000\000" # Uses: 912
"\000\000\000\000\000\000\000\007" # Uses: 1009
"\001\352\377\377" # Uses: 1006
"\000\261P\335" # Uses: 943
"\376\377\377\377\377\377\377\377" # Uses: 905
"\017\000\000\000\000\000\000\000" # Uses: 911
"\377\360\000\000" # Uses: 904
"\002\000" # Uses: 943
"\000\000\000\000\000\000\000 " # Uses: 968
"\000\000\000\000\000\000\000\243" # Uses: 920
"\251\252\252\252\252\252\252\002" # Uses: 915
"\004\030\370\377" # Uses: 910
"\000\000\000\026" # Uses: 877
"\037\000\000\000\000\000\000\000" # Uses: 876
"Q\000" # Uses: 933
"\377\377\377\377\377\377\377X" # Uses: 821
"\000\000\000\000\000\000\000\015" # Uses: 804
"\376\377\374\024" # Uses: 819
"\000\000\000;" # Uses: 873
"\377\377\377\377\377\377\377\003" # Uses: 792
"\275\000" # Uses: 787
"\033\000\000\000\000\000\000\000" # Uses: 776
"<@\000\376" # Uses: 790
"\004\000" # Uses: 793
"\001\000\000\000\000\000\0007" # Uses: 780
"\377\006" # Uses: 689
"<\355\337\377" # Uses: 724
"\000\000\0007" # Uses: 728
"\000\000\000\013" # Uses: 709
"\005\000\000\000\000\000\000\000" # Uses: 712
"\003\000" # Uses: 705
"\364\004\000\000\000\000\000\000" # Uses: 694
"\377\377\357\377" # Uses: 707
"[\000\000\000" # Uses: 681
"\000\000\000\000\000\000\000\035" # Uses: 664
"\004\000\000\000" # Uses: 639
"\001\000\000\000\000\000\000\004" # Uses: 633
"\000\000\000\000\000\000\000\020" # Uses: 572
"UUUUUUU\005" # Uses: 587
"\006\000" # Uses: 555
"\034\000\000\000" # Uses: 587
"\000\000\000\000\000\000\000\375" # Uses: 595
"\035\000\000\000\000\000\000\000" # Uses: 543
"\020\000\000\000\000\000\000\000" # Uses: 543
"\001\000\000\000\000\000\001|" # Uses: 513
"+\000" # Uses: 507
"\377_\000\000\000\000\000\000" # Uses: 517
"R\360\377\377" # Uses: 488
"\031\000" # Uses: 424
"\377\000\000\000" # Uses: 385
"\004\004\000\000\000\000\000\000" # Uses: 443
"<\000\000\000\000\000\000\000" # Uses: 351
"\000\000\000\000\000\000\003\332" # Uses: 397
"\260|\005\377" # Uses: 354
"\377\377\377;" # Uses: 298
"\000\036" # Uses: 284
"\376\377\376 " # Uses: 288
"\034\000\000\000\000\000\000\000" # Uses: 313
"\017\020\360\377" # Uses: 288
"\016\011\000\000\000\000\000\000" # Uses: 285
"\001\004" # Uses: 276
"\001\000\000\000\000\000\000O" # Uses: 229
"\001-" # Uses: 226
")\000\000\000\000\000\000\000" # Uses: 187
"\000<" # Uses: 208
"\001\000\000\000\000\000\000\213" # Uses: 173
"\000\377\340\000" # Uses: 154
"\377\032" # Uses: 126
"\376\377\377\377\377\377\377\017" # Uses: 120
"\007\000\000\000\000\000\000\000" # Uses: 99
"\267\000\000\000" # Uses: 91
"\001\000\000\000\000\000\0008" # Uses: 80
"\377\377\377\377\377\377\3779" # Uses: 65
"\000\000\000\004" # Uses: 57
###### End of recommended dictionary. ######
Done 1760574 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_decoder/ -max_total_time=120 /tmp/tmp.IWGshC4G1n corpus/hpack_decoder`
```

## hpack_round_trip
command: cargo fuzz run -s none hpack_round_trip /tmp/tmp.gGIMpcWFJQ corpus/hpack_round_trip -- -max_total_time=120
exit: 0
seconds: 122
```
"W\000\000\000\000\000\000\000" # Uses: 346
"\012*\012\012\012\012\012\012\012\012" # Uses: 382
"\377\377\377\377\377\377\377\003" # Uses: 383
"\001H\377\377" # Uses: 329
"\012\012\377\377\377\377\377\377\377\377" # Uses: 334
"\000\000\000\007\000\000\000\000\000\000" # Uses: 334
"\377\360" # Uses: 330
"\005\005)\005\005" # Uses: 315
"%\000\000\000\000\000\000\000" # Uses: 331
"\000\000\000\017" # Uses: 377
"\005\005\005\005" # Uses: 345
"\012\012\012\012\012\000\012\012\012\012" # Uses: 337
"\017\000\000\000" # Uses: 285
"\001\006\000\000\000\000\000\000" # Uses: 328
"\016p" # Uses: 306
"\000\000\000\000\000\036T\023" # Uses: 292
"\000\000\000\000\000\000\000\010" # Uses: 297
"\200\377\377\377\377\377\377\370" # Uses: 296
"\317\025\023\000\000\000\000\000" # Uses: 309
"\005\005\005\025\005" # Uses: 307
"S\000" # Uses: 297
"\377\000\000\000\000\000\000\000" # Uses: 278
"\000\000\000\000\000\000\001\030" # Uses: 282
"\376\000\000\000\000\000\000\000" # Uses: 286
"0\000" # Uses: 262
">\000" # Uses: 254
"\001\000\000\000\000\000\000\023" # Uses: 260
"\377\377" # Uses: 237
"\001\200" # Uses: 244
"l\245\002\000\000\000\000\000" # Uses: 264
"333333333\377\0013\005\005\005\005\005\005\006\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005\005" # Uses: 258
"\011\000" # Uses: 230
"\021\021:\021\021\377\377\377\377\377\377\013\000\0000\000\377" # Uses: 212
"\005\005\006\005\005" # Uses: 204
";\000\000\000\000\000\000\000" # Uses: 245
"\005\005@\005\005" # Uses: 223
"\013\000\000\000\000\000\000\000\007\000\000\000\000\000\000\000\000\000\032\000\000\000\007\000\000\000\000\000\000\000\377\377\376\377\000\377\013\000\000\000\000\000\000\000\007\000\000\000\000\000\000\000\000\000\007\000\000\000\007\000\000\000\000\000" # Uses: 194
"\001\000\017\340" # Uses: 199
"\001\252\252\252\252\252\252\252" # Uses: 205
"\027\000\000\000\000\000\000\000" # Uses: 192
"\000\000\000\000\000\000\000\340" # Uses: 216
"; \013\000\000\000\000\000\000\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\030\201w.e8ample.com\003\005https\002\001/\011\037Mozil" # Uses: 178
"--------------\033--------------" # Uses: 185
"#\000\000\000\000\000\000\000" # Uses: 174
"\377K" # Uses: 170
"\377\345" # Uses: 169
"\000\377\005\005\005" # Uses: 148
"\373\000\000\000\000\000\000\000" # Uses: 150
"\005*\005\005\005" # Uses: 149
"\030%\030\030\030\030\030\030" # Uses: 150
"\377\377\377\001" # Uses: 154
"\001]" # Uses: 154
"\001\000\000\000\000\000\000\030" # Uses: 141
"e\000\000\000\000\000\000\000" # Uses: 129
"\001\010" # Uses: 118
"\232\232\232\232\232" # Uses: 111
"\000\000\000\000\000\000\000_" # Uses: 114
"\267U\016\000\000\000\000\000" # Uses: 140
"\377-" # Uses: 106
"\000\000\000\000\000\000\000\011" # Uses: 109
"\005\005\001" # Uses: 119
"3333\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214\214" # Uses: 104
"\260\017\000\000" # Uses: 115
"\037\000\000\000\000\000\000\000" # Uses: 105
"\000\000\000Q" # Uses: 95
"\005\005\005\377\377" # Uses: 98
"\377\377\377v" # Uses: 116
"\377%" # Uses: 98
"\225\000\000\000\000\000\000\000" # Uses: 102
"\005\005\00533" # Uses: 67
"\350\000\000\000\000\000\000\000" # Uses: 64
" \000\000\000" # Uses: 52
"\034\000" # Uses: 44
"\012\000\000\000" # Uses: 42
"\004\005q\005\005" # Uses: 30
", zst\030\030\030" # Uses: 17
"\021\000\000\000" # Uses: 23
"\005\005\005\005\340" # Uses: 8
###### End of recommended dictionary. ######
Done 1626937 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/hpack_round_trip -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/hpack_round_trip/ -max_total_time=120 /tmp/tmp.gGIMpcWFJQ corpus/hpack_round_trip`
```

## http2_frame_decoder
command: cargo fuzz run -s none http2_frame_decoder /tmp/tmp.phBopCgMBG corpus/http2_frame_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
"\000d\377\273" # Uses: 1090
"\001\354\377\305" # Uses: 1081
"A\006\000\000" # Uses: 1075
"\205\000\000\000\000\000\000\000" # Uses: 1018
"\000\000-\370" # Uses: 1025
"\000\000\000\000\000\000\000\020" # Uses: 963
"\001\000\377\335" # Uses: 966
"\377\377\377\377\377\377\377\012" # Uses: 968
"\002\000\000\000\000\000\000\000" # Uses: 959
"\011\012\000\000" # Uses: 867
"\022$" # Uses: 917
"I\000\000\000\000\000\000\000" # Uses: 897
"\327\002\000\000\000\000\000\000" # Uses: 844
"\312\006\015\000" # Uses: 910
"\377\377\377\377\377\377\377w" # Uses: 814
"\001\000\004\372" # Uses: 890
"\377\010" # Uses: 843
"\377\377\377\377\377\377\377\003" # Uses: 818
"\000\000\000\000\000\000\001 " # Uses: 813
"\005\000\000\000\000\000\000\000" # Uses: 760
"\377\377\377\377\377\377\377\330" # Uses: 745
"p\377R\000" # Uses: 757
"y\002\000\000\000\000\000\000" # Uses: 761
"x\372\000\000" # Uses: 780
"\000\000\000\000" # Uses: 674
"\001\007" # Uses: 710
"\010\000\000\000" # Uses: 740
"\377\377\377\377\377\377\001\272" # Uses: 731
"\017\377\377\377\377\377\377\377" # Uses: 704
"R`\000\000" # Uses: 681
"\017\000\000\000" # Uses: 711
"\037\000\000\000\000\000\000\000" # Uses: 695
"\000\000\000\011" # Uses: 698
"\377\377\377\377\377\377\004\234" # Uses: 630
"\253\000\000\000\000\000\000\000" # Uses: 664
"\377\377\377\377\377\377\377\000" # Uses: 583
"\236wx\000" # Uses: 609
"\000\000\007-" # Uses: 573
"\001\000\000\000\000\000\010\025" # Uses: 554
"\252\005" # Uses: 563
"`\000\000\000\000\000\000\000" # Uses: 525
"\001\377\371\233" # Uses: 521
"\035\000\000\000" # Uses: 499
"\000\000\000\000\000\000\000c" # Uses: 534
"\000\000\000\000\000\000\001\016" # Uses: 510
"_\000\000\000\000\000\000\000" # Uses: 493
"\001\001mT" # Uses: 535
"\373\377\377\000" # Uses: 473
"d\377d\000" # Uses: 455
"\000\000\000\000\000\000\005p" # Uses: 412
"\304\000\000\000" # Uses: 398
"\007\000\000\000\000\000\000\000" # Uses: 400
"\001\377\376\232" # Uses: 418
"\322\000\000\000\000\000\000\000" # Uses: 383
"&\010\000\000\000\000\000\000" # Uses: 365
"\001g\3770" # Uses: 345
"\035ab\000" # Uses: 316
"z\001\000\000\000\000\000\000" # Uses: 343
"x\001\000\000\000\000\000\000" # Uses: 299
"\377d_\261" # Uses: 341
"\001\377\377&" # Uses: 329
"\274\376*\000" # Uses: 276
"\000\314" # Uses: 254
"\377\377\377\001" # Uses: 232
"\000\000\000\000\000\000\000\013" # Uses: 193
"<\374\017\000" # Uses: 242
"\001\000\000\000\000\000\000\003" # Uses: 210
"\377\376x\017" # Uses: 228
"\377\377\377\377\377\377-\206" # Uses: 196
"\021\000\000\000\000\000\000\000" # Uses: 145
"\376\376d\000" # Uses: 141
"\373\370\001\000\000\000\000\000" # Uses: 96
"\377\377\377\377" # Uses: 76
"\377\377\377\377\377\377\377\251" # Uses: 48
"\003\000\000\000\000\000\000\000" # Uses: 32
"\377\023\377\247" # Uses: 21
"\225\010\000\000\000\000\000\000" # Uses: 14
"\344\377\006\000" # Uses: 7
###### End of recommended dictionary. ######
Done 2091557 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder/ -max_total_time=120 /tmp/tmp.phBopCgMBG corpus/http2_frame_decoder`
```

## http2_frame_decoder_adapter
command: cargo fuzz run -s none http2_frame_decoder_adapter /tmp/tmp.RJBZMbtW5M corpus/http2_frame_decoder_adapter -- -max_total_time=120
exit: 0
seconds: 121
```
"\273\001\000\000" # Uses: 505
"\000\000\000\000\000\000\000\035" # Uses: 504
"\0000" # Uses: 477
"v:" # Uses: 442
"\000\000:t" # Uses: 443
"\023\000\000\000\000\000\000\000" # Uses: 438
"\021\001" # Uses: 448
"\001\000\000\000\000\000\000G" # Uses: 415
"\377\377\377\377\377\377\377\021" # Uses: 436
"\000\000\000\000\000\000\000\030" # Uses: 451
"9\000\000\000\000\000\000\000" # Uses: 446
"G\000" # Uses: 435
"\377\3778\304" # Uses: 443
"\377\377\377\377\377\377\377\240" # Uses: 419
")~" # Uses: 451
"\373:" # Uses: 445
"m:\000\000" # Uses: 409
"\000K" # Uses: 430
"\001\000\000\000\000\0007\230" # Uses: 424
"\000;\000\000" # Uses: 397
";\026" # Uses: 370
"\001\000\000\000\000\000\000\205" # Uses: 378
"\004\000\000\000\000\000\000\000" # Uses: 378
"\206\036" # Uses: 399
")\000\000\000\000\000\000\000" # Uses: 339
"\001\000\000\000\000\000\000x" # Uses: 344
"<\323\301\023\000\000\000\000" # Uses: 324
"\001h" # Uses: 347
"\001\000\000\005" # Uses: 304
"Q\000\000\000\000\000\000\000" # Uses: 296
"\177\004" # Uses: 265
"\000\000\000\000\000\000\000A" # Uses: 290
"H\002\000\000\000\000\000\000" # Uses: 294
"\001\000\000\000\000\000\000`" # Uses: 266
"\001\0009\246" # Uses: 269
"\236\000\000\000\000\000\000\000" # Uses: 264
"\001\252\252\252\252\252\252\253" # Uses: 291
"\267:" # Uses: 278
"A\000\000\000\000\000\000\000" # Uses: 290
"\\\003\000\000\000\000\000\000" # Uses: 295
"\000\000\000\000\000\0006\260" # Uses: 273
"\377\023\000\000" # Uses: 258
"\377\377:\000" # Uses: 241
"\001\000\000\000\000\000\000\020" # Uses: 250
"\001\000\000\000\000\000\000M" # Uses: 274
"\377\377\377\377\377\377\377D" # Uses: 257
":\274" # Uses: 267
"\001\000\000\000\000\000\0006" # Uses: 238
":\000" # Uses: 257
"\333:\000\000" # Uses: 231
"\377\377\377\377\377\377\377\020" # Uses: 213
"\007\000" # Uses: 180
"\005UUUUUUU" # Uses: 181
"y\011\000\000\000\000\000\000" # Uses: 180
"\2011" # Uses: 155
"\377\377\377\377\377\377\377\034" # Uses: 160
"\272\000" # Uses: 178
"G\000\000\000\000\000\000\000" # Uses: 142
"\026\000" # Uses: 136
"\001\000\000\000\000\000(\331" # Uses: 113
"\377\377\377\377\377\377\377}" # Uses: 118
"\002\000" # Uses: 119
"\377J" # Uses: 106
"\022\275" # Uses: 112
"\001\000\000\000\000\000\000}" # Uses: 97
"j\005" # Uses: 75
"\000\000\000\000\000\000\000\"" # Uses: 63
"\000\000*\202\304*gu" # Uses: 60
"\001\000\000\000\000\000\000>" # Uses: 73
"\366\000\000\000\000\000\000\000" # Uses: 44
"\001\000\000\000\000\000\001\015" # Uses: 67
"e%" # Uses: 38
"y\000\000\000\000\000\000\000" # Uses: 32
"\001\000\000\000\000\000\000d" # Uses: 31
"\021\002\000\000\000\000\000\000" # Uses: 22
"\000\000\000\000\000\000\000\031" # Uses: 20
"\001\000\000\000\000\000\0005" # Uses: 5
"\201\000\000\000\000\000\000\000" # Uses: 0
###### End of recommended dictionary. ######
Done 3038152 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http2_frame_decoder_adapter -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http2_frame_decoder_adapter/ -max_total_time=120 /tmp/tmp.RJBZMbtW5M corpus/http2_frame_decoder_adapter`
```

## http_chunked_decoder
command: cargo fuzz run -s none http_chunked_decoder /tmp/tmp.SfyD98wyAV corpus/http_chunked_decoder -- -max_total_time=120
exit: 0
seconds: 122
```
#21124300	REDUCE cov: 133 ft: 572 corp: 160/12394b lim: 4096 exec/s: 195595 rss: 42Mb L: 823/1320 MS: 5 ShuffleBytes-ChangeBinInt-InsertByte-PersAutoDict-EraseBytes- DE: "\001\000\000\000\000\000\000\006"-
#21164879	REDUCE cov: 133 ft: 572 corp: 160/12391b lim: 4096 exec/s: 194173 rss: 42Mb L: 31/1320 MS: 4 EraseBytes-ChangeByte-ChangeASCIIInt-CrossOver-
#21447787	REDUCE cov: 133 ft: 572 corp: 160/12390b lim: 4096 exec/s: 194979 rss: 42Mb L: 331/1320 MS: 3 CrossOver-ChangeASCIIInt-EraseBytes-
#21489873	REDUCE cov: 133 ft: 572 corp: 160/12374b lim: 4096 exec/s: 195362 rss: 42Mb L: 807/1320 MS: 1 EraseBytes-
#21542774	REDUCE cov: 133 ft: 572 corp: 160/12371b lim: 4096 exec/s: 195843 rss: 42Mb L: 328/1320 MS: 1 EraseBytes-
#21796521	REDUCE cov: 133 ft: 572 corp: 160/12369b lim: 4096 exec/s: 194611 rss: 42Mb L: 29/1320 MS: 2 EraseBytes-ShuffleBytes-
#21911298	REDUCE cov: 133 ft: 572 corp: 160/12365b lim: 4096 exec/s: 195636 rss: 42Mb L: 803/1320 MS: 2 CMP-EraseBytes- DE: "\000\000\000\000\000\000u\320"-
#22272979	REDUCE cov: 133 ft: 572 corp: 160/12364b lim: 4096 exec/s: 195377 rss: 42Mb L: 79/1320 MS: 1 EraseBytes-
#22425106	REDUCE cov: 133 ft: 572 corp: 160/12362b lim: 4096 exec/s: 195000 rss: 42Mb L: 22/1320 MS: 2 CrossOver-EraseBytes-
#22477686	REDUCE cov: 133 ft: 572 corp: 160/12359b lim: 4096 exec/s: 195458 rss: 42Mb L: 40/1320 MS: 5 ChangeBinInt-ChangeBit-ChangeASCIIInt-ChangeByte-EraseBytes-
#22567463	REDUCE cov: 133 ft: 572 corp: 160/12358b lim: 4096 exec/s: 196238 rss: 42Mb L: 175/1320 MS: 2 ChangeBit-EraseBytes-
#22604579	REDUCE cov: 133 ft: 572 corp: 160/12349b lim: 4096 exec/s: 194867 rss: 42Mb L: 404/1320 MS: 1 EraseBytes-
#22664545	REDUCE cov: 133 ft: 572 corp: 160/12347b lim: 4096 exec/s: 195384 rss: 42Mb L: 326/1320 MS: 1 EraseBytes-
#22992397	REDUCE cov: 133 ft: 572 corp: 160/12346b lim: 4096 exec/s: 196516 rss: 42Mb L: 39/1320 MS: 2 ChangeASCIIInt-EraseBytes-
#23051858	REDUCE cov: 133 ft: 572 corp: 160/12338b lim: 4096 exec/s: 195354 rss: 42Mb L: 243/1320 MS: 1 EraseBytes-
#23105635	REDUCE cov: 133 ft: 572 corp: 160/12334b lim: 4096 exec/s: 195810 rss: 42Mb L: 799/1320 MS: 2 ChangeBinInt-EraseBytes-
#23317108	REDUCE cov: 133 ft: 572 corp: 160/12333b lim: 4096 exec/s: 195942 rss: 42Mb L: 174/1320 MS: 3 ChangeBit-ChangeByte-EraseBytes-
#23392201	REDUCE cov: 133 ft: 572 corp: 160/12328b lim: 4096 exec/s: 196573 rss: 42Mb L: 99/1320 MS: 3 CrossOver-CopyPart-EraseBytes-
#23394920	REDUCE cov: 133 ft: 572 corp: 160/12316b lim: 4096 exec/s: 196595 rss: 42Mb L: 787/1320 MS: 4 EraseBytes-ChangeBit-ChangeBinInt-CopyPart-
#23515317	REDUCE cov: 133 ft: 572 corp: 160/12315b lim: 4096 exec/s: 195960 rss: 42Mb L: 29/1320 MS: 2 ChangeBinInt-EraseBytes-
#23545113	REDUCE cov: 133 ft: 572 corp: 160/12314b lim: 4096 exec/s: 196209 rss: 42Mb L: 336/1320 MS: 1 EraseBytes-
#23646758	DONE   cov: 133 ft: 572 corp: 160/12314b lim: 4096 exec/s: 195427 rss: 42Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\005\225" # Uses: 41111
"\000\000\000\000\000\000\000\010" # Uses: 41182
"\001\000\000\000" # Uses: 43264
"\377\377" # Uses: 43670
"\001\000\000\000\000\000\000\006" # Uses: 41264
"\001\000\000\000\000\000\000\000" # Uses: 41021
"\377\377\377\377\377\377\377\006" # Uses: 41128
"\377\004" # Uses: 43148
"\013\000\000\000\000\000\000\000" # Uses: 41458
"!\000\000\000\000\000\000\000" # Uses: 40890
"\377\024" # Uses: 43555
"\377\022" # Uses: 43511
"\002\000\000\000\000\000\000\000" # Uses: 40961
"\000\000\000\000\000\000\000\000" # Uses: 40757
"\011\000\000\000" # Uses: 42620
"\001\020" # Uses: 43053
"\001\022" # Uses: 42948
"\001;" # Uses: 43201
"\010\000" # Uses: 42903
"\003\000\000\000\000\000\000\000" # Uses: 41002
"\000\000" # Uses: 43347
"P\000\000\000" # Uses: 43123
"6\000\000\000\000\000\000\000" # Uses: 40820
"\027\000" # Uses: 43216
"\013\000\000\000" # Uses: 42616
"\000\000\000\000\000\000\000\011" # Uses: 40774
"\377\377\377\377\377\377\377\377" # Uses: 40670
"\020\000\000\000" # Uses: 42646
"\377\377\377\272" # Uses: 42474
"\000\000\000\000" # Uses: 42686
"\000\000\000\000\000\000\000\001" # Uses: 40456
"L\001\000\000\000\000\000\000" # Uses: 40597
"\377\377\000\020" # Uses: 41968
"\032\000\000\000" # Uses: 41858
"%\000\000\000\000\000\000\000" # Uses: 39839
"\022\000\000\000\000\000\000\000" # Uses: 39882
"\001\000\000\000\000\000\000\010" # Uses: 39682
"%\000" # Uses: 42013
"\000\000\000\000\000\000\000\025" # Uses: 39098
"A\000\000\000\000\000\000\000" # Uses: 39113
"\021\000" # Uses: 40404
"\026\000" # Uses: 39790
"\377\377\377\005" # Uses: 39512
"\000\000\000\000\000\000\0006" # Uses: 37132
"\377\007" # Uses: 35142
"\000\000\000\000\000\000\000>" # Uses: 28868
"\000\015" # Uses: 29762
"/\000" # Uses: 28495
"\005\000" # Uses: 27444
"\311\000" # Uses: 22587
"\030\000" # Uses: 21831
"\000e" # Uses: 20586
"\006\000\000\000" # Uses: 17728
"\013\000" # Uses: 12652
"\000\000\000\000\000\000u\320" # Uses: 2639
###### End of recommended dictionary. ######
Done 23646758 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_chunked_decoder -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_chunked_decoder/ -max_total_time=120 /tmp/tmp.SfyD98wyAV corpus/http_chunked_decoder`
```

## http_proxy_client_socket
command: cargo fuzz run -s none http_proxy_client_socket /tmp/tmp.kU2nfdTAWh corpus/http_proxy_client_socket -- -max_total_time=120
exit: 0
seconds: 122
```
"\201\377\377\377" # Uses: 406
"\377\377\377\020" # Uses: 393
"kid" # Uses: 376
"~\377\377\377\377\377\377\377" # Uses: 395
"\377\377\377\377\377\377\377\012" # Uses: 381
"tt-cook" # Uses: 391
"\001\000\000\000\000\000\000\005" # Uses: 351
"2\001" # Uses: 326
"con6ent-length" # Uses: 313
"kot" # Uses: 329
"\177\377\377\377\377\377\377\377" # Uses: 382
"\001\000\000\035" # Uses: 330
"tte" # Uses: 297
"\377\377\377\201" # Uses: 347
"codi-enc" # Uses: 300
"f\345m," # Uses: 346
"seie" # Uses: 335
"\377\377\377\377\377\377\377\000" # Uses: 316
"\010\000\000\000\000\000\000\000" # Uses: 309
"set-aoo" # Uses: 285
"con6entlength" # Uses: 286
"co" # Uses: 268
"\377\011" # Uses: 305
"ttekie" # Uses: 292
"\375\377\377?" # Uses: 295
"ecoding" # Uses: 257
"cqntenelt-ng`0" # Uses: 242
"\377\034" # Uses: 262
"\000\000" # Uses: 230
"\000\000\000\004" # Uses: 213
"\011\000" # Uses: 225
"prou" # Uses: 207
"\001\001" # Uses: 234
"tr~odin" # Uses: 191
"centticate" # Uses: 192
"\002\227" # Uses: 177
"\001n\263\344S\006\353>" # Uses: 169
"\377\377\377\377\377\377\377\007" # Uses: 194
"pron-yuatxiee" # Uses: 186
"\377\007" # Uses: 179
"locate" # Uses: 179
"proconauthenticat^" # Uses: 173
"\000\021" # Uses: 174
"\377\377\377\310" # Uses: 160
"ki" # Uses: 149
"cg" # Uses: 156
"proxy-authentnticate" # Uses: 162
"con6ejt-le" # Uses: 149
"N\357tl" # Uses: 156
"codio" # Uses: 114
"\2156U}" # Uses: 135
"\362\377\377\377" # Uses: 137
"\026\000\000\000" # Uses: 120
"\000\000\000\005" # Uses: 108
"ioding" # Uses: 112
"\001\000\000\000\000\000\000\020" # Uses: 90
"\377\006" # Uses: 115
"nsfraok" # Uses: 114
"\377\377\377\377\377\377\377)" # Uses: 79
"\001\000\000\007" # Uses: 90
"proxy-prox-cookie" # Uses: 87
"TO`K" # Uses: 85
"proxy-" # Uses: 75
"loca|ion" # Uses: 70
"\036\000" # Uses: 83
"kae" # Uses: 78
"\001\000\000\021" # Uses: 70
"\377\377\377\005" # Uses: 66
"K\000\000\000\000\000\000\000" # Uses: 44
"\376\377\377\215" # Uses: 65
"proxy-autt-co" # Uses: 62
"\366\377\377\377" # Uses: 53
"cate" # Uses: 45
"\213t\031\310" # Uses: 31
"idio" # Uses: 22
"content-lengt2" # Uses: 20
"\377\377\377\377\377\377\377y" # Uses: 18
"pro+y-authenticate" # Uses: 1
###### End of recommended dictionary. ######
Done 1662721 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_proxy_client_socket -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_proxy_client_socket/ -max_total_time=120 /tmp/tmp.kU2nfdTAWh corpus/http_proxy_client_socket`
```

## http_response_headers
command: cargo fuzz run -s none http_response_headers /tmp/tmp.jDmgDNVcdc corpus/http_response_headers -- -max_total_time=120
exit: 0
seconds: 121
```
"2\001\000\000" # Uses: 1607
"\013\013 2" # Uses: 1575
"\003\377\377\377\377\377\377\377" # Uses: 1565
"/\001\000\000" # Uses: 1468
"http://foo/ntent-L" # Uses: 1380
"ocios:" # Uses: 1408
"4\001" # Uses: 1466
"\377\377\377\377\377\377\377\010" # Uses: 1360
"\377\377\377\377\377\377\377\017" # Uses: 1339
"5\001\000\000" # Uses: 1303
"\001\000\000\000\000\000\000\006" # Uses: 1332
"\004p!\007" # Uses: 1301
"\377\377\377\002" # Uses: 1255
"\013\013 1" # Uses: 1234
"h htttp:/\271K" # Uses: 1195
"\377\377\377\377\377\377\377S" # Uses: 1186
"200*OK" # Uses: 1145
"\377\377\377\377\377\377\001\371" # Uses: 1227
"\2002" # Uses: 1247
"\001\000" # Uses: 1166
"\023S?\346" # Uses: 1246
"\377\377\377\000" # Uses: 1119
"ocion: \332Loon:" # Uses: 1100
"oo ooa/bok" # Uses: 1119
"\013\013 a" # Uses: 1045
"\001\000\001\220" # Uses: 1069
"http://foo/bar?key=\344\366/1.1 301 Moved" # Uses: 947
"oh: 2/" # Uses: 1115
"\357cion:" # Uses: 998
"\013\013\013ection: clos\377\377" # Uses: 1017
"3\001\000\000" # Uses: 1065
"\311\000\000\000" # Uses: 1007
"@cion:" # Uses: 982
"o/" # Uses: 943
"-\001" # Uses: 903
"h\261 01 Moved1." # Uses: 895
"\000\000\000\000\000\000\000\001" # Uses: 951
"ocion:0" # Uses: 932
"cati::" # Uses: 891
"o\030ion:" # Uses: 862
"1524\024-OK" # Uses: 902
"\363cion:" # Uses: 920
"\377\377\377\377\377\377\001\003" # Uses: 852
"-21455LK" # Uses: 763
"\377\377\377\377\377\377\377\023" # Uses: 715
"\377\377\377\377\377\377\000\000" # Uses: 671
"\004\000\000\000\000\000\000\000" # Uses: 763
"\014\302" # Uses: 731
"on" # Uses: 678
"@cion*" # Uses: 565
"56394 Over-Lb\316a] /? x" # Uses: 570
"http\344\366\374" # Uses: 580
"\001\015\353\331" # Uses: 608
"-2455" # Uses: 551
".1 301" # Uses: 597
"0\001\000\000" # Uses: 505
"oci\177nraanHL:" # Uses: 454
"\377\377\377\377\377\377\377}" # Uses: 439
"c:nooi" # Uses: 416
"\377\377\377\377\377\377\377\015" # Uses: 431
"56394 Over-Lb \316]a/? x" # Uses: 327
"\013\0133" # Uses: 359
"G\000\000\000" # Uses: 315
"\013+\013 1" # Uses: 297
"\"4" # Uses: 315
"te" # Uses: 313
"\006\000\000\000" # Uses: 218
"4\316" # Uses: 226
"\0014" # Uses: 185
"\377\377\000-" # Uses: 207
"\236\"te" # Uses: 167
"ociOn:" # Uses: 165
"\001\252\252\252\252\252\252\252" # Uses: 161
"ocionb" # Uses: 128
"-2455511111111110" # Uses: 130
"\013\013  3" # Uses: 145
"hxeTOK" # Uses: 44
"ocion<" # Uses: 17
###### End of recommended dictionary. ######
Done 3363081 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_response_headers -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_response_headers/ -max_total_time=120 /tmp/tmp.jDmgDNVcdc corpus/http_response_headers`
```

## http_stream_parser
command: cargo fuzz run -s none http_stream_parser /tmp/tmp.eIr6nnwf1g corpus/http_stream_parser -- -max_total_time=120
exit: 0
seconds: 122
```
"\272\001\000\000\000\000\000\000" # Uses: 1240
"4201" # Uses: 1224
"\366\244\323A" # Uses: 1256
"\002\000\000\000\000\000\000\000" # Uses: 1287
"\242\222\213\025" # Uses: 1196
"\001\002" # Uses: 1191
"99" # Uses: 1145
"\256B\273/" # Uses: 1187
"\377\377\376\216" # Uses: 1273
"\350\232j\347" # Uses: 1210
"\012\252\252\252\252\252\252\252" # Uses: 1233
"\000\000\000\000\000\000\000\200" # Uses: 1073
"2\227z\353" # Uses: 1183
"\377\377\377 4" # Uses: 1088
"\257\257ll" # Uses: 1127
"+\377" # Uses: 1087
"\011\000\000\000\000\000\000\000" # Uses: 1089
"\001\000" # Uses: 1037
"\377\377\377\377\377\377\377'" # Uses: 1022
"\317\032m\306" # Uses: 1039
"3o" # Uses: 1123
"42\0321" # Uses: 993
"\003\000\000\000\000\000\000\000" # Uses: 1012
"W4" # Uses: 981
"\007\000\000\000" # Uses: 966
"\203\001\000\000\000\000\000\000" # Uses: 894
"`bb\361" # Uses: 963
"\004\000\000\000" # Uses: 964
"-1" # Uses: 883
"\006UUUUUUU" # Uses: 849
"\377\377\377\377\377\377\377?" # Uses: 872
"o\330w0" # Uses: 866
"\001\000\000\000\000\000\001W" # Uses: 845
"\252\252\252\252\252\252\252\012" # Uses: 846
"\254o\216\320" # Uses: 873
"\000\000\000\005" # Uses: 683
"4\023" # Uses: 758
"\377\377\377\377\377\377\001\023" # Uses: 699
"\377\3642*" # Uses: 703
"qT\337n" # Uses: 760
"\200\377\377\377\377\377\377\377" # Uses: 717
"\356\017\332\363" # Uses: 666
"\211!;\216" # Uses: 674
">\264$u" # Uses: 661
"\226R\205m" # Uses: 677
"on.;gc" # Uses: 671
"!3" # Uses: 640
"\005\000\000\000" # Uses: 602
"\327A\244\325" # Uses: 552
"\345\032HN" # Uses: 551
"(4" # Uses: 574
"\251\252\252\252\252\252\252\012" # Uses: 508
"24" # Uses: 471
"\004UUUUUUU" # Uses: 504
"\377\377\377\000" # Uses: 463
"04199 OK" # Uses: 511
"q{I\251" # Uses: 465
"\305\362" # Uses: 383
"k\001\000\000\000\000\000\000" # Uses: 351
"\210\003\000\000\000\000\000\000" # Uses: 366
"\334\267h\007" # Uses: 365
"\377\377\377\377\377\377\014\001" # Uses: 288
"\000\000\000\000\000\000\000\\" # Uses: 258
"\377\377\377\377\377\002\377\377" # Uses: 246
"\377\377\377 2" # Uses: 260
"\3422" # Uses: 189
"\347\326\325H" # Uses: 202
"VO\306\034" # Uses: 147
"1\005" # Uses: 132
"-\322\360\354" # Uses: 104
"\000\000\000\000\000\000\000\003" # Uses: 93
"\031\342\260*" # Uses: 88
"\005UUUUUUU" # Uses: 113
"-02K" # Uses: 75
"\327\266-\017" # Uses: 62
"71" # Uses: 37
"H@" # Uses: 30
"555555555555555555554 0n2" # Uses: 13
###### End of recommended dictionary. ######
Done 2361356 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/http_stream_parser -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/http_stream_parser/ -max_total_time=120 /tmp/tmp.eIr6nnwf1g corpus/http_stream_parser`
```

## https_record_rdata
command: cargo fuzz run -s none https_record_rdata /tmp/tmp.qOefehCYZS corpus/https_record_rdata -- -max_total_time=120
exit: 0
seconds: 121
```
#52080128	REDUCE cov: 350 ft: 1204 corp: 329/18Kb lim: 4096 exec/s: 441357 rss: 43Mb L: 50/521 MS: 1 EraseBytes-
#53062179	REDUCE cov: 350 ft: 1204 corp: 329/18Kb lim: 4096 exec/s: 442184 rss: 43Mb L: 145/521 MS: 1 EraseBytes-
#53169474	DONE   cov: 350 ft: 1204 corp: 329/18Kb lim: 4096 exec/s: 439417 rss: 43Mb
###### Recommended dictionary. ######
"\005\000\000\000\000\000\000\000" # Uses: 69062
"\377\377" # Uses: 69625
"\001\000\000\000\000\000\000\000" # Uses: 69017
"\003\000\000\000\000\000\000\000" # Uses: 69420
"\000\000" # Uses: 69796
"\001\000\000\000" # Uses: 69900
"\001\000" # Uses: 70266
"\377\377\377\377" # Uses: 69553
"\000\000\000\000\000\000\000\001" # Uses: 69648
"\002\000\000\000\000\000\000\000" # Uses: 68792
"\007\000\000\000\000\000\000\000" # Uses: 69251
"\000\000\000\000\000\000\000\000" # Uses: 68961
"\004\000\000\000\000\000\000\000" # Uses: 69080
"\001\000\000\000\000\000\000\003" # Uses: 69147
"\001\000\000\000\000\000\000\014" # Uses: 69583
"L\000\000\000\000\000\000\000" # Uses: 69144
"\000\000\000\000\000\000\000\002" # Uses: 69142
"\000\000\000\000" # Uses: 69342
"\001\000\000\000\000\000\000\002" # Uses: 68758
"\017\000\000\000\000\000\000\000" # Uses: 68791
",\000" # Uses: 69392
"\377\377\377\377\377\377\377\000" # Uses: 68772
",\000\000\000\000\000\000\000" # Uses: 69216
"\376\377\377\377\377\377\377\377" # Uses: 68847
"\001\000\000\000\000\000\000\001" # Uses: 68477
"\000\000\000\000\000\000\000E" # Uses: 68814
"-\000" # Uses: 69123
"\001\000\000\000\000\000\000\020" # Uses: 68362
"0\000\000\000\000\000\000\000" # Uses: 68899
"\021\000\000\000\000\000\000\000" # Uses: 68781
"\001\000\000\000\000\000\000\010" # Uses: 68579
":\000\000\000\000\000\000\000" # Uses: 68224
"chromium.org" # Uses: 66574
"chromium.o;g" # Uses: 65736
"\372\000\000\000\000\000\000\000" # Uses: 67947
"\011\000" # Uses: 69190
"\000\000\000\000\000\000\000\023" # Uses: 68274
"\000\000\000\000\000\000\000\377" # Uses: 68597
"\001\000\000\000\000\000\000\011" # Uses: 68128
"\377\377\377\377\377\377\377-" # Uses: 67775
"\377\377\377\377\377\3779\016" # Uses: 67699
"b\000" # Uses: 68823
"\007\000\000\000\200\000\000\000.org" # Uses: 65035
"c;romilm.org" # Uses: 64573
"\001\010" # Uses: 67668
"\012\000\000\000" # Uses: 68059
"\001\000\000\000\000\000\000\223" # Uses: 67282
"\370\377\377\377" # Uses: 67858
"\001." # Uses: 67568
"\015\000\000\000\000\000\000\000" # Uses: 66487
"\000\014" # Uses: 67159
"\334\377\377\377" # Uses: 66463
"\000\000\000\000\000\000\000\021" # Uses: 65074
"\000\000\000\000\000\000\000'" # Uses: 65270
"chromium.orw" # Uses: 61505
"\253\252\252\252\252\252\252\012" # Uses: 63713
"\244\377\377\377" # Uses: 64606
"\000\000\000\357" # Uses: 62928
"/\000\000\000" # Uses: 62201
"\377\377\377\377\377\377\377\377" # Uses: 60304
"^\000" # Uses: 59686
"(\000" # Uses: 59035
"\000\000\000\367" # Uses: 57824
"\242\377\377\377" # Uses: 57624
"O\000\000\000\000\000\000\000" # Uses: 55589
"\000\000\000=" # Uses: 55014
"\243\377\377\377" # Uses: 54866
"c;romium.o\023\000" # Uses: 51324
"\377\377\377\376" # Uses: 52938
"chroqium.org" # Uses: 49008
"\346oo" # Uses: 47629
"\010\000" # Uses: 40526
"\000A" # Uses: 35051
"\377\377\377\377\377\377\3773" # Uses: 34270
###### End of recommended dictionary. ######
Done 53169474 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/https_record_rdata -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/https_record_rdata/ -max_total_time=120 /tmp/tmp.qOefehCYZS corpus/https_record_rdata`
```

## json_reader
command: cargo fuzz run -s none json_reader /tmp/tmp.rGItHCboKR corpus/json_reader -- -max_total_time=120
exit: 0
seconds: 122
```
"\377\377\377\377\377\377\377$" # Uses: 1930
"mo2036" # Uses: 2050
"Oersi8p" # Uses: 2015
"bool[[" # Uses: 2068
"N\000\000\000\000\000\000\000" # Uses: 1979
"mor{" # Uses: 2137
"Ver" # Uses: 2140
"Snur" # Uses: 2020
"Blockce" # Uses: 2050
"\377\377\377\211" # Uses: 2091
"me" # Uses: 2143
":\000\000\000" # Uses: 2018
"\377\377\3779" # Uses: 2089
"@\000\000\000\000\000\000\000" # Uses: 1919
"BlOckeAC[122." # Uses: 1804
"\001\000\000\000\000\000\000\011" # Uses: 1988
"\001\000" # Uses: 2036
"BlockeAC[\357\277\275\357" # Uses: 1776
"\034\000\000\000\000\000\000\000" # Uses: 1842
"BlockeAEck" # Uses: 1739
"$\000\000\000\000\000\000\000" # Uses: 1865
"\001\000\000\023" # Uses: 1865
"\000\000\000@" # Uses: 1863
"\011\000\000\000" # Uses: 1794
"BlockeAC[12" # Uses: 1733
"\000\000\000\364" # Uses: 1845
"Blockuocke" # Uses: 1777
"Blocke [22." # Uses: 1677
"BlockeAECte?" # Uses: 1660
"\254\000\000\000\000\000\000\000" # Uses: 1776
"\377\377\377\377\377\377\377\000" # Uses: 1678
"\235\000\000\000\000\000\000\000" # Uses: 1705
"\377\377" # Uses: 1790
"BlOc" # Uses: 1737
"BlockeAECck" # Uses: 1605
"\377\377\377\377\377\377\377\013" # Uses: 1623
"Veen" # Uses: 1725
"Vn" # Uses: 1711
"Alo+te" # Uses: 1700
"\315\314\314\014" # Uses: 1620
"\377\377\377\352" # Uses: 1669
"\033\000\000\000\000\000\000\000" # Uses: 1588
"%\000\000\000\000\000\000\000" # Uses: 1671
"BlockeAe" # Uses: 1549
"Conte[[true]\357" # Uses: 1521
"Cont" # Uses: 1688
"Co" # Uses: 1694
"BloRkeockeAECte" # Uses: 1447
"BlOckeACssssse" # Uses: 1410
"\000\000\000\000\000\000\000\010" # Uses: 1450
"BlOckeAC" # Uses: 1541
"\376\377\377\372" # Uses: 1529
"BlOckeAC[1" # Uses: 1458
"Bloc+e" # Uses: 1529
" \001\000\000\000\000\000\000" # Uses: 1435
"Blos" # Uses: 1467
"BlockeAE" # Uses: 1421
"\356\377\377\377" # Uses: 1388
"\377+" # Uses: 1512
"\000\000\001\000" # Uses: 1420
"Blocu" # Uses: 1195
"\003\000\000\000" # Uses: 1248
"BloEAee?" # Uses: 1158
"@lockeAE+te" # Uses: 1095
"q\376\377\377" # Uses: 1063
"\355\000\000\000\000\000\000\000" # Uses: 1088
"BleA" # Uses: 878
"Ve" # Uses: 921
",\000\000\000" # Uses: 768
"\004\000\000\000" # Uses: 796
"\023\000\000\000\000\000\000\000" # Uses: 726
"Seqeriquenc" # Uses: 691
"\000\000\000\000\177\377\377\377" # Uses: 709
"BlockeAE+te" # Uses: 412
"\001\000\000\000\000\000\000\024" # Uses: 358
"Blocue], [22" # Uses: 198
"Bqockuockl" # Uses: 112
"Blocu\357\277\275e[]2," # Uses: 88
###### End of recommended dictionary. ######
Done 5849381 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/json_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/json_reader/ -max_total_time=120 /tmp/tmp.rGItHCboKR corpus/json_reader`
```

## merkle_tree
command: cargo fuzz run -s none merkle_tree /tmp/tmp.al8BG0ejr2 corpus/merkle_tree -- -max_total_time=120
exit: 0
seconds: 121
```
#2992166	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48260 rss: 42Mb L: 164/1600 MS: 5 ChangeBit-ChangeByte-CopyPart-ChangeByte-EraseBytes-
#3009553	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48541 rss: 42Mb L: 298/1600 MS: 2 InsertByte-EraseBytes-
#3028007	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48838 rss: 42Mb L: 297/1600 MS: 4 EraseBytes-CMP-CrossOver-InsertRepeatedBytes- DE: "\002\000\000\000\000\000\000\000"-
#3076161	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48065 rss: 42Mb L: 162/1600 MS: 4 ChangeBinInt-ChangeBit-EraseBytes-CMP- DE: "\374\377\377\377"-
#3142514	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48346 rss: 42Mb L: 161/1600 MS: 3 ChangeBinInt-ChangeByte-EraseBytes-
#3243175	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48405 rss: 42Mb L: 295/1600 MS: 1 EraseBytes-
#3245662	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48442 rss: 42Mb L: 291/1600 MS: 2 InsertByte-EraseBytes-
#3285359	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48314 rss: 42Mb L: 290/1600 MS: 2 EraseBytes-InsertRepeatedBytes-
#3362280	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48032 rss: 42Mb L: 289/1600 MS: 1 EraseBytes-
#3393806	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48482 rss: 42Mb L: 353/1600 MS: 1 EraseBytes-
#3573519	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48290 rss: 42Mb L: 288/1600 MS: 3 PersAutoDict-CopyPart-EraseBytes- DE: "\000\000\000\000\000\000\000\005"-
#3820765	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48364 rss: 42Mb L: 256/1600 MS: 1 EraseBytes-
#4022080	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 47881 rss: 42Mb L: 186/1600 MS: 5 EraseBytes-InsertByte-CopyPart-PersAutoDict-ShuffleBytes- DE: "\377\377\377\377"-
#4030896	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 47986 rss: 42Mb L: 177/1600 MS: 1 EraseBytes-
#4047472	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48184 rss: 42Mb L: 165/1600 MS: 1 EraseBytes-
#4053365	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48254 rss: 42Mb L: 163/1600 MS: 3 PersAutoDict-ChangeBit-EraseBytes- DE: "d\001\000\000\000\000\000\000"-
#4103256	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48273 rss: 42Mb L: 160/1600 MS: 1 EraseBytes-
#4194304	pulse  cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 48210 rss: 42Mb
#4828513	REDUCE cov: 187 ft: 587 corp: 101/22Kb lim: 4096 exec/s: 47807 rss: 42Mb L: 96/1600 MS: 2 InsertByte-EraseBytes-
#4901446	NEW    cov: 187 ft: 589 corp: 102/22Kb lim: 4096 exec/s: 48053 rss: 42Mb L: 96/1600 MS: 3 PersAutoDict-ChangeBit-CopyPart- DE: "\000\000\000\000"-
#4950721	NEW    cov: 187 ft: 590 corp: 103/23Kb lim: 4096 exec/s: 48065 rss: 42Mb L: 606/1600 MS: 5 EraseBytes-EraseBytes-EraseBytes-InsertByte-CMP- DE: "\000\000\000\377\377\377\000\017"-
#5007997	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47695 rss: 42Mb L: 536/1600 MS: 1 EraseBytes-
#5030231	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47906 rss: 42Mb L: 507/1600 MS: 4 PersAutoDict-ChangeByte-CrossOver-EraseBytes- DE: "\000\000"-
#5036347	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47965 rss: 42Mb L: 326/1600 MS: 1 EraseBytes-
#5047422	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 48070 rss: 42Mb L: 291/1600 MS: 5 CMP-InsertRepeatedBytes-ChangeBinInt-PersAutoDict-EraseBytes- DE: "\000\000\000\000"-"\001\000\000\010"-
#5073619	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47864 rss: 42Mb L: 264/1600 MS: 2 ChangeASCIIInt-EraseBytes-
#5141102	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 48047 rss: 42Mb L: 229/1600 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#5157608	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47755 rss: 42Mb L: 215/1600 MS: 1 CrossOver-
#5169316	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47864 rss: 42Mb L: 164/1600 MS: 3 ChangeASCIIInt-ShuffleBytes-EraseBytes-
#5171672	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47885 rss: 42Mb L: 139/1600 MS: 1 EraseBytes-
#5181753	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47979 rss: 42Mb L: 109/1600 MS: 1 EraseBytes-
#5272266	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47929 rss: 42Mb L: 768/1600 MS: 3 ChangeBinInt-InsertRepeatedBytes-EraseBytes-
#5291312	REDUCE cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 48102 rss: 42Mb L: 97/1600 MS: 1 EraseBytes-
#5771162	DONE   cov: 187 ft: 590 corp: 103/22Kb lim: 4096 exec/s: 47695 rss: 42Mb
###### Recommended dictionary. ######
"UUUUUUU\005" # Uses: 13133
"\000\000\000\000" # Uses: 13065
"\000\000\000\000\000\000\000\017" # Uses: 13122
"\376\377\377\377\377\377\377\007" # Uses: 13139
"\377\377\377\377" # Uses: 13097
"\001\000\000\000\000\000\001\022" # Uses: 13073
"\037\000\000\000\000\000\000\000" # Uses: 13167
"\001\000\000\000\000\000\000\006" # Uses: 13164
"\001\000\000\000\000\000\000\020" # Uses: 13219
"6\000\000\000\000\000\000\000" # Uses: 13192
"\001\000" # Uses: 12984
"\004UUUUUUU" # Uses: 13105
"\001\000\000\000\000\000\000\001" # Uses: 13032
"\377\377" # Uses: 13497
"\006\000\000\000\000\000\000\000" # Uses: 13023
"\001\000\000\010" # Uses: 13232
"\001\000\000\000" # Uses: 13201
"\010\000\000\000\000\000\000\000" # Uses: 13107
"tneG" # Uses: 13142
"\000\000\000\000\000\000\000\005" # Uses: 13371
"\000\000\000\000\000\000\000\003" # Uses: 12969
"R\000\000\000\000\000\000\000" # Uses: 13167
"\377\377\377\377\377\377\377\016" # Uses: 13062
"\000\000" # Uses: 12932
"\001\000\000\000\000\000\000\017" # Uses: 12907
"\022\000\000\000\000\000\000\000" # Uses: 13143
"\007\377\377\377\377\377\377\377" # Uses: 12866
"\000\000\000\374" # Uses: 12988
"\001\001\000\000\000\000\000\000" # Uses: 12982
"\376\377\377\377\377\377\377\377" # Uses: 12994
"\007\000\000\000\000\000\000\000" # Uses: 12864
"d\001\000\000\000\000\000\000" # Uses: 12924
"\001\000\000\000\000\000\000\000" # Uses: 12723
"\000\000\000\000\000\000\001@" # Uses: 12866
"\000\000\000\000\000\000\000\001" # Uses: 12825
"\376\377\377\377" # Uses: 12836
"\001\000\000\000\000\000\000\005" # Uses: 12964
"\005UUUUUUV" # Uses: 12045
"\000\000\000\370" # Uses: 7469
" \000\000\000\000\000\000\000" # Uses: 6288
"\002\000\000\000\000\000\000\000" # Uses: 5910
"\374\377\377\377" # Uses: 5937
"\000\000\000\377\377\377\000\017" # Uses: 1718
###### End of recommended dictionary. ######
Done 5771162 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/merkle_tree -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/merkle_tree/ -max_total_time=120 /tmp/tmp.al8BG0ejr2 corpus/merkle_tree`
```

## mtc_anchor
command: cargo fuzz run -s none mtc_anchor /tmp/tmp.Ajft6YWa1c corpus/mtc_anchor -- -max_total_time=120
exit: 0
seconds: 121
```
#6690560	REDUCE cov: 435 ft: 690 corp: 128/11716b lim: 4096 exec/s: 66243 rss: 42Mb L: 158/1407 MS: 1 EraseBytes-
#6706751	REDUCE cov: 435 ft: 690 corp: 128/11709b lim: 4096 exec/s: 65752 rss: 42Mb L: 197/1407 MS: 1 EraseBytes-
#6781557	REDUCE cov: 435 ft: 690 corp: 128/11707b lim: 4096 exec/s: 65840 rss: 42Mb L: 117/1407 MS: 1 EraseBytes-
#6818828	REDUCE cov: 435 ft: 690 corp: 128/11682b lim: 4096 exec/s: 66202 rss: 42Mb L: 549/1407 MS: 1 EraseBytes-
#6828264	REDUCE cov: 435 ft: 690 corp: 128/11677b lim: 4096 exec/s: 65656 rss: 42Mb L: 147/1407 MS: 1 EraseBytes-
#6894001	REDUCE cov: 435 ft: 690 corp: 128/11676b lim: 4096 exec/s: 65657 rss: 42Mb L: 1070/1407 MS: 2 CMP-EraseBytes- DE: "\377\011"-
#6901892	REDUCE cov: 435 ft: 690 corp: 128/11669b lim: 4096 exec/s: 65732 rss: 42Mb L: 148/1407 MS: 1 EraseBytes-
#6966174	REDUCE cov: 435 ft: 690 corp: 128/11668b lim: 4096 exec/s: 65718 rss: 42Mb L: 48/1407 MS: 2 ChangeBinInt-EraseBytes-
#6977151	REDUCE cov: 435 ft: 690 corp: 128/11652b lim: 4096 exec/s: 65822 rss: 42Mb L: 627/1407 MS: 2 CopyPart-EraseBytes-
#6991963	REDUCE cov: 435 ft: 690 corp: 128/11650b lim: 4096 exec/s: 65961 rss: 42Mb L: 146/1407 MS: 2 ChangeByte-EraseBytes-
#7022064	REDUCE cov: 435 ft: 690 corp: 128/11649b lim: 4096 exec/s: 65626 rss: 42Mb L: 146/1407 MS: 1 EraseBytes-
#7182777	REDUCE cov: 435 ft: 690 corp: 128/11648b lim: 4096 exec/s: 65897 rss: 42Mb L: 44/1407 MS: 3 ChangeBinInt-CopyPart-EraseBytes-
#7201933	REDUCE cov: 435 ft: 690 corp: 128/11638b lim: 4096 exec/s: 66072 rss: 42Mb L: 1060/1407 MS: 1 EraseBytes-
#7242505	REDUCE cov: 435 ft: 690 corp: 128/11637b lim: 4096 exec/s: 65840 rss: 42Mb L: 67/1407 MS: 2 ChangeBit-EraseBytes-
#7254705	REDUCE cov: 435 ft: 690 corp: 128/11607b lim: 4096 exec/s: 65951 rss: 42Mb L: 645/1407 MS: 5 ChangeASCIIInt-ChangeBinInt-ChangeBit-ShuffleBytes-EraseBytes-
#7278996	REDUCE cov: 435 ft: 690 corp: 128/11606b lim: 4096 exec/s: 66172 rss: 42Mb L: 157/1407 MS: 1 EraseBytes-
#7300022	REDUCE cov: 435 ft: 690 corp: 128/11595b lim: 4096 exec/s: 65765 rss: 42Mb L: 551/1407 MS: 1 EraseBytes-
#7348969	REDUCE cov: 435 ft: 690 corp: 128/11594b lim: 4096 exec/s: 66206 rss: 42Mb L: 196/1407 MS: 2 ShuffleBytes-EraseBytes-
#7352280	REDUCE cov: 435 ft: 690 corp: 128/11593b lim: 4096 exec/s: 65645 rss: 42Mb L: 145/1407 MS: 1 EraseBytes-
#7369949	REDUCE cov: 435 ft: 690 corp: 128/11582b lim: 4096 exec/s: 65803 rss: 42Mb L: 337/1407 MS: 4 ChangeByte-EraseBytes-CopyPart-CopyPart-
#7451686	REDUCE cov: 435 ft: 690 corp: 128/11579b lim: 4096 exec/s: 65944 rss: 42Mb L: 154/1407 MS: 2 ChangeBinInt-EraseBytes-
#7489740	REDUCE cov: 435 ft: 690 corp: 128/11564b lim: 4096 exec/s: 65699 rss: 42Mb L: 534/1407 MS: 4 PersAutoDict-EraseBytes-ChangeBinInt-CopyPart- DE: "\001\000\000\000\000\000\013\347"-
#7501071	REDUCE cov: 435 ft: 690 corp: 128/11547b lim: 4096 exec/s: 65798 rss: 42Mb L: 517/1407 MS: 1 EraseBytes-
#7503185	REDUCE cov: 435 ft: 690 corp: 128/11518b lim: 4096 exec/s: 65817 rss: 42Mb L: 616/1407 MS: 4 CopyPart-ChangeBit-CopyPart-EraseBytes-
#7555407	REDUCE cov: 435 ft: 690 corp: 128/11509b lim: 4096 exec/s: 65699 rss: 42Mb L: 508/1407 MS: 2 CMP-EraseBytes- DE: "\000\000\005\237"-
#7570209	REDUCE cov: 435 ft: 690 corp: 128/11495b lim: 4096 exec/s: 65827 rss: 42Mb L: 168/1407 MS: 2 EraseBytes-PersAutoDict- DE: "\377\377\377\377\377\377\000*"-
#7573817	REDUCE cov: 435 ft: 690 corp: 128/11493b lim: 4096 exec/s: 65859 rss: 42Mb L: 335/1407 MS: 3 InsertByte-ChangeASCIIInt-EraseBytes-
#7597395	REDUCE cov: 435 ft: 690 corp: 128/11487b lim: 4096 exec/s: 66064 rss: 42Mb L: 111/1407 MS: 3 ChangeASCIIInt-ChangeBinInt-EraseBytes-
#7615567	REDUCE cov: 435 ft: 690 corp: 128/11481b lim: 4096 exec/s: 65651 rss: 42Mb L: 105/1407 MS: 2 ShuffleBytes-EraseBytes-
#7620233	REDUCE cov: 435 ft: 690 corp: 128/11473b lim: 4096 exec/s: 65691 rss: 42Mb L: 500/1407 MS: 1 EraseBytes-
#7630774	REDUCE cov: 435 ft: 690 corp: 128/11472b lim: 4096 exec/s: 65782 rss: 42Mb L: 151/1407 MS: 1 EraseBytes-
#7698415	REDUCE cov: 435 ft: 690 corp: 128/11470b lim: 4096 exec/s: 65798 rss: 42Mb L: 226/1407 MS: 1 EraseBytes-
#7943365	DONE   cov: 435 ft: 690 corp: 128/11470b lim: 4096 exec/s: 65647 rss: 42Mb
###### Recommended dictionary. ######
"\370\377\377\377\377\377\377\177" # Uses: 20371
"\376\377\377\377\377\377\377\003" # Uses: 20226
"\377\177" # Uses: 21760
"\377\377\377\377\377\377\377\027" # Uses: 20299
"\000\000\000\000" # Uses: 21349
"\001\200" # Uses: 21760
"\000\000\000\025" # Uses: 21027
"\013\000" # Uses: 21979
"\005\000\000\000" # Uses: 20969
"\017\000\000\000\000\000\000\000" # Uses: 20113
"0\025\006\012+\006\001" # Uses: 20565
"\011\000\000\000\000\000\000\000" # Uses: 20260
"\377\377\377\377\377\377\377L" # Uses: 19994
"\201\000\000\000" # Uses: 21269
"\275\000\000\000\000\000\000\000" # Uses: 20134
"\201\000" # Uses: 21130
"\000\000\000\200" # Uses: 20533
"72.72.72.44.72.72.72.72.72.72.44.72.72.72.41.72.72.72.104.72.72." # Uses: 13920
"89.2096625.38.16089.1" # Uses: 16690
"122.68717412227.266338298.268435450.0.536870787.266338298.50.209" # Uses: 13567
"0 \006\012+\006\001\004\001\202\332K/\001\014\02247" # Uses: 16911
"\377\377\377\374" # Uses: 19861
".\000\000\000\000\000\000\000" # Uses: 18704
"\371\377\377\377" # Uses: 19034
"\011\000\000\000" # Uses: 18943
"\372\377\377\377" # Uses: 18683
"0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0." # Uses: 12695
"\011\000" # Uses: 19395
"\017\000\000 " # Uses: 18968
"\201\000\000\000\000\000\000\000" # Uses: 17862
"\377\377\377\377\377\377\377\001" # Uses: 14317
"\256\016\000\000\000\000\000\000" # Uses: 13940
"\001\036" # Uses: 12057
"\377\377\377\375" # Uses: 10486
"\003\033" # Uses: 10656
"128.0.0.0.0.0.72.72.72.0.33.72057559678184607.108.54535776737684" # Uses: 7168
"\001\000\000\000\000\000\013\347" # Uses: 9563
"K/\001\014a4.72.72.72.72.72.72.48.36.6.10.0.36.1.4.1.44363.47.1.12.22." # Uses: 6371
"\001\000\000\000\000\000\000\334" # Uses: 6248
"\375\377\377\377\377\003\000\000" # Uses: 3728
"\000\000\000\000\000\000\001r" # Uses: 3773
"\377\377\377\377\377\377\000*" # Uses: 2535
"\377\011" # Uses: 2225
"\000\000\005\237" # Uses: 810
###### End of recommended dictionary. ######
Done 7943365 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/mtc_anchor -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/mtc_anchor/ -max_total_time=120 /tmp/tmp.Ajft6YWa1c corpus/mtc_anchor`
```

## name_constraints
command: cargo fuzz run -s none name_constraints /tmp/tmp.YiFcaCs04b corpus/name_constraints -- -max_total_time=120
exit: 0
seconds: 122
```
"\006\000" # Uses: 33431
"\237\000\000\003" # Uses: 33217
"\001\000\000\000\000\000\000J" # Uses: 33162
"\000\000\000\000\000\000\000:" # Uses: 33193
"\000\000\000\000\000\000\001\350" # Uses: 33068
"U\004\010" # Uses: 33279
"\011\000\000\000" # Uses: 33219
"\001\000" # Uses: 33005
"\005\000\000@" # Uses: 33034
"\000\000\000\015" # Uses: 32842
"\014\000" # Uses: 32912
"\030\000\000@" # Uses: 32533
"e&" # Uses: 32586
" \000\000\020" # Uses: 32669
"\021\000\000 " # Uses: 32552
"\033\000\000 " # Uses: 32303
"\011\001\000\000\000\000\000\000" # Uses: 32241
"-------%-" # Uses: 32452
"U\004\360" # Uses: 32226
"---%--%--" # Uses: 31926
"\013\000\000@" # Uses: 31830
"-----%^" # Uses: 32248
"\000\000\000\030" # Uses: 31909
"--\010" # Uses: 32061
"\035\000\000\000\000\000\000\000" # Uses: 31869
"\371\000\000\000\000\000\000\000" # Uses: 31726
"0\022\240\0200\016\201\014\200\377" # Uses: 31302
"@\000\000\015" # Uses: 31147
"\200\000" # Uses: 30928
"c\000\000\000\000\000\000\000\006\023" # Uses: 30169
"\022\000\000@" # Uses: 29976
"U+\006" # Uses: 30022
"(\000\000\000\000\000\000\000" # Uses: 29803
"\024\000\000\000\000\000\000\000" # Uses: 29436
"\377\377\377\223" # Uses: 29719
"\000\000\000\000\000\000\000\025" # Uses: 29670
"\010\004-" # Uses: 29639
"\377\004\006" # Uses: 29401
"U\004*" # Uses: 29628
"\001\000\000\000\000\000\000\002" # Uses: 29193
"!\000\000\020" # Uses: 28945
"cal90&\244$0\"" # Uses: 29088
"U)\006" # Uses: 29105
"U\001\000" # Uses: 29239
"c*l90uus1\000" # Uses: 28328
"\253\373\367" # Uses: 28305
"1e" # Uses: 28467
"\245\004\006" # Uses: 27735
"\021\000\000\000" # Uses: 27677
"?p" # Uses: 27289
"\001\000\000\023" # Uses: 26712
" \000\000\006" # Uses: 27125
"U\001" # Uses: 27107
"U\004\375" # Uses: 27100
"\001\000\000\014" # Uses: 27065
"u\004\010" # Uses: 27026
"um" # Uses: 26653
"\376\376" # Uses: 25973
"\236\001" # Uses: 25803
"W\004\006" # Uses: 25866
"\001\000\000\000\000\000\000\035" # Uses: 25854
"U\006\023" # Uses: 25225
"jp" # Uses: 24639
"\001\000\000\000\000\000\000P" # Uses: 24655
"~\004\010" # Uses: 24043
"\255\000\000\000\000\000\000\000" # Uses: 23571
"\034\001\000\000\000\000\000\000" # Uses: 22615
"\000\000\375\320" # Uses: 21876
"1\004\006" # Uses: 21745
"/p" # Uses: 21440
"\377\377\377\374" # Uses: 19786
"\375\320" # Uses: 15453
"\000\000\000\000\000\000\000\024" # Uses: 14896
"\001\000\000\000\000\000\000\001" # Uses: 14835
"\377\022" # Uses: 6994
"\017\000\000 " # Uses: 5928
"\000\026" # Uses: 5435
"\001\020" # Uses: 17
###### End of recommended dictionary. ######
Done 53632815 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/name_constraints -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/name_constraints/ -max_total_time=120 /tmp/tmp.YiFcaCs04b corpus/name_constraints`
```

## net_process_statements
command: cargo fuzz run -s none net_process_statements /tmp/tmp.kUajUXJ00i corpus/net_process_statements -- -max_total_time=120
exit: 0
seconds: 121
```
#25627766	REDUCE cov: 701 ft: 1728 corp: 592/105Kb lim: 4580 exec/s: 264203 rss: 43Mb L: 259/989 MS: 1 EraseBytes-
#25793611	REDUCE cov: 701 ft: 1728 corp: 592/105Kb lim: 4580 exec/s: 263200 rss: 43Mb L: 528/989 MS: 5 ChangeBit-ShuffleBytes-ChangeBinInt-EraseBytes-PersAutoDict- DE: "\371\001\000\000\000\000\000\000"-
#25978864	REDUCE cov: 701 ft: 1728 corp: 592/105Kb lim: 4580 exec/s: 262412 rss: 43Mb L: 490/989 MS: 3 InsertRepeatedBytes-EraseBytes-CMP- DE: "\323\001\000\000\000\000\000\000"-
#26462066	REDUCE cov: 701 ft: 1728 corp: 592/105Kb lim: 4580 exec/s: 262000 rss: 43Mb L: 558/989 MS: 2 PersAutoDict-EraseBytes- DE: "\027\002\000\000\000\000\000\000"-
#26731231	REDUCE cov: 701 ft: 1728 corp: 592/105Kb lim: 4580 exec/s: 262070 rss: 43Mb L: 573/989 MS: 5 ChangeASCIIInt-EraseBytes-InsertRepeatedBytes-InsertByte-PersAutoDict- DE: "&\002\000\000\000\000\000\000"-
#26982976	NEW    cov: 701 ft: 1732 corp: 593/107Kb lim: 4580 exec/s: 261970 rss: 43Mb L: 1600/1600 MS: 5 CrossOver-ChangeByte-ChangeASCIIInt-CopyPart-CrossOver-
#27020402	NEW    cov: 701 ft: 1733 corp: 594/108Kb lim: 4580 exec/s: 262334 rss: 43Mb L: 1600/1600 MS: 1 CrossOver-
#27269748	NEW    cov: 701 ft: 1734 corp: 595/110Kb lim: 4580 exec/s: 262209 rss: 43Mb L: 1600/1600 MS: 1 CrossOver-
#28190822	REDUCE cov: 701 ft: 1734 corp: 595/110Kb lim: 4580 exec/s: 261026 rss: 43Mb L: 66/1600 MS: 4 EraseBytes-EraseBytes-PersAutoDict-CMP- DE: "\325\001\000\000\000\000\000\000"-"#\000\000\000\000\000\000\000"-
#28208774	NEW    cov: 701 ft: 1735 corp: 596/110Kb lim: 4580 exec/s: 258796 rss: 43Mb L: 576/1600 MS: 2 ChangeASCIIInt-CopyPart-
#28359859	REDUCE cov: 701 ft: 1735 corp: 596/110Kb lim: 4580 exec/s: 260182 rss: 43Mb L: 558/1600 MS: 5 InsertRepeatedBytes-ChangeByte-InsertByte-PersAutoDict-EraseBytes- DE: "\027\002\000\000\000\000\000\000"-
#28480446	REDUCE cov: 701 ft: 1735 corp: 596/110Kb lim: 4580 exec/s: 258913 rss: 43Mb L: 42/1600 MS: 2 ShuffleBytes-EraseBytes-
#28680503	NEW    cov: 703 ft: 1739 corp: 597/110Kb lim: 4580 exec/s: 258382 rss: 43Mb L: 61/1600 MS: 2 CopyPart-ChangeBit-
#28818705	NEW    cov: 705 ft: 1741 corp: 598/110Kb lim: 4580 exec/s: 259627 rss: 43Mb L: 64/1600 MS: 2 ChangeBinInt-CopyPart-
#28835898	REDUCE cov: 705 ft: 1741 corp: 598/110Kb lim: 4580 exec/s: 259782 rss: 43Mb L: 558/1600 MS: 3 PersAutoDict-InsertRepeatedBytes-EraseBytes- DE: "\027\002\000\000\000\000\000\000"-
#28847602	REDUCE cov: 705 ft: 1741 corp: 598/110Kb lim: 4580 exec/s: 259888 rss: 43Mb L: 545/1600 MS: 4 InsertByte-EraseBytes-CopyPart-CMP- DE: "\012\002\000\000\000\000\000\000"-
#28891477	REDUCE cov: 705 ft: 1741 corp: 598/110Kb lim: 4580 exec/s: 257959 rss: 43Mb L: 490/1600 MS: 5 ChangeBit-PersAutoDict-ChangeBinInt-PersAutoDict-EraseBytes- DE: "\323\001\000\000\000\000\000\000"-"\000\000\000\000\000\000\000\026"-
#29828284	NEW    cov: 706 ft: 1742 corp: 599/111Kb lim: 4580 exec/s: 257140 rss: 43Mb L: 213/1600 MS: 2 ChangeBinInt-ChangeByte-
#30732427	REDUCE cov: 706 ft: 1743 corp: 600/111Kb lim: 4580 exec/s: 256103 rss: 43Mb L: 534/1600 MS: 3 ChangeBit-CrossOver-CrossOver-
#30759668	NEW    cov: 706 ft: 1744 corp: 601/111Kb lim: 4580 exec/s: 256330 rss: 43Mb L: 213/1600 MS: 1 CopyPart-
#30834970	NEW    cov: 706 ft: 1745 corp: 602/112Kb lim: 4580 exec/s: 256958 rss: 43Mb L: 576/1600 MS: 2 CrossOver-CrossOver-
#30894108	NEW    cov: 706 ft: 1747 corp: 603/112Kb lim: 4580 exec/s: 257450 rss: 43Mb L: 576/1600 MS: 3 ChangeBit-ChangeASCIIInt-CopyPart-
#30927058	DONE   cov: 706 ft: 1747 corp: 603/112Kb lim: 4580 exec/s: 255595 rss: 43Mb
###### Recommended dictionary. ######
"\001\000\000\000" # Uses: 73357
"\320\000@A" # Uses: 72575
"\377\377\377\377\377\377\377\377" # Uses: 72613
"\005\000\000\000\000\000\000\000" # Uses: 72613
"PNCA" # Uses: 73216
"\001\000\000\000\000\000\000\004" # Uses: 72102
"L\000\000\000\000\000\000\000" # Uses: 72231
"\000\000\000\000\000\000\000:" # Uses: 72601
"!\000\000\000\000\000\000\000" # Uses: 71853
"\001\000\000\000\000\000\000:" # Uses: 71643
"\004\000\000\000\000\000\000\000" # Uses: 72048
"\000\000\000\000\000\000\000\000" # Uses: 71126
"\377\377\377\377\377\377\377\001" # Uses: 69933
",ACN" # Uses: 69762
"{AC\363" # Uses: 69012
"\000\000\000\000\000\000\000\026" # Uses: 68664
"\001\000\000\000\000\000\000\036" # Uses: 68900
"MCA," # Uses: 68685
"PNC9" # Uses: 68731
"4\000\000\000\000\000\000\000" # Uses: 68130
"H\000\000\000\000\000\000\000" # Uses: 68227
"ONCA" # Uses: 67957
"\000\000\000\036" # Uses: 67880
"\000@NP" # Uses: 67733
"DNO5" # Uses: 64538
"8\000\000\000\000\000\000\000" # Uses: 64280
":\000\000\000\000\000\000\000" # Uses: 63862
"G\000\000\000\000\000\000\000" # Uses: 57289
"M\001\000\000\000\000\000\000" # Uses: 56127
"\377\377\377\377\377\377\377\010" # Uses: 56079
"\027\000\000\000\000\000\000\000" # Uses: 56204
"(CNP" # Uses: 55540
"QNCA" # Uses: 53823
"\206\000\000\000\000\000\000\000" # Uses: 53665
")\002\000\000\000\000\000\000" # Uses: 51383
"\237\001\000\000\000\000\000\000" # Uses: 50573
"\306\003\000\000\000\000\000\000" # Uses: 45802
"\014\013\013\013" # Uses: 43759
"\005\000\000\000\000\000\000\200" # Uses: 41040
">===" # Uses: 39929
"\033\002\000\000\000\000\000\000" # Uses: 36510
"\377\001\000\000\000\000\000\000" # Uses: 36945
"\025\002\000\000\000\000\000\000" # Uses: 28909
"\376\377\377\377\377\377\377\377" # Uses: 24939
"\325\001\000\000\000\000\000\000" # Uses: 24524
"\377\377\377\377\377\377\377\003" # Uses: 23689
"\371\001\000\000\000\000\000\000" # Uses: 23047
"&\002\000\000\000\000\000\000" # Uses: 21166
"\207\001\000\000\000\000\000\000" # Uses: 19296
"\027\002\000\000\000\000\000\000" # Uses: 13289
"\023\000NP" # Uses: 10128
"\323\001\000\000\000\000\000\000" # Uses: 8537
"#\000\000\000\000\000\000\000" # Uses: 4629
"\012\002\000\000\000\000\000\000" # Uses: 3469
###### End of recommended dictionary. ######
Done 30927058 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/net_process_statements -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/net_process_statements/ -max_total_time=120 /tmp/tmp.kUajUXJ00i corpus/net_process_statements`
```

## nsswitch_reader
command: cargo fuzz run -s none nsswitch_reader /tmp/tmp.gPd4NcgfUT corpus/nsswitch_reader -- -max_total_time=120 -dict=dict/nsswitch_reader.dict
exit: 0
seconds: 122
```
"\001\000\000\000\000\006\304\215" # Uses: 4712
"\001\000\000\000\000\000\000\020" # Uses: 4811
"\004\000\000\000" # Uses: 4608
"\001\000\000\003" # Uses: 4678
"\000\000\000\000\000\000\000\003" # Uses: 4475
"\002\000\000\000" # Uses: 4532
"\003\001\000\000\000\000\000\000" # Uses: 4447
"\000\000\000\000\000\000\000\014" # Uses: 4587
"\015\000\000\000\000\000\000\000" # Uses: 4460
"\005\000\000\000\000\000\000\000" # Uses: 4435
"\001\000\000\000\000\000\004\000" # Uses: 4512
"k\000\000\000\000\000\000\000" # Uses: 4397
"\002\377\377\377\377\377\377\377" # Uses: 4446
"VUUUUUUU" # Uses: 4374
"A\000\000\000\000\000\000\000" # Uses: 4323
"\001\000\000\000\000\000\000\007" # Uses: 4484
"^\001\000\000\000\000\000\000" # Uses: 4461
"\021\000\000\000\000\000\000\000" # Uses: 4271
"\252\252\252\252\252\252\252*" # Uses: 4346
"\036\000\000\000\000\000\000\000" # Uses: 4317
"\000\000\000\000\000\000\000r" # Uses: 4319
"\003\000\000\000\000\000\000\000" # Uses: 4215
"\000\000\000\003" # Uses: 4249
"\000\000\000\000\000\000\000\022" # Uses: 4271
"\001\000\000\000\000\000\000\021" # Uses: 4171
"\216\001\000\000\000\000\000\000" # Uses: 4217
"\001\000\000\000\000\000\000\014" # Uses: 4124
"5\000\000\000\000\000\000\000" # Uses: 4073
"O\000\000\000\000\000\000\000" # Uses: 4038
"1\000\000\000\000\000\000\000" # Uses: 4090
"\000\000\000\000\000\000\000\001" # Uses: 3942
"\001\000\000\000\000\000\000\036" # Uses: 3857
"\001\003" # Uses: 4025
"\377\377\377\377\377\377\377\035" # Uses: 3934
"3\000\000\000\000\000\000\000" # Uses: 3851
"\000\000\000\000\000\000\000." # Uses: 3832
"!\000\000\000\000\000\000\000" # Uses: 3773
"\000\000\000\000\000\000\000\020" # Uses: 3673
"t\000\000\000\000\000\000\000" # Uses: 3801
"\001\000\000\000\000\000\000\002" # Uses: 3813
"\024\000\000\000\000\000\000\000" # Uses: 3628
"\000\000\000\000\000\000\000B" # Uses: 3671
"\001\000\000\000\000\000\000\001" # Uses: 3642
"\000\000\000\000\000\000\000\015" # Uses: 3490
"\027\000\000\000\000\000\000\000" # Uses: 3243
"\377\377\377\002" # Uses: 3292
"\000\000\000\000\000\000\000\037" # Uses: 2927
"\000\000\000\000\000\000\000\031" # Uses: 2943
"\377\000\000\000\000\000\000\000" # Uses: 2801
"\001\000\000\000\000\000\001\000" # Uses: 2747
"\004\377\377\377\377\377\377\377" # Uses: 2634
"]\000\000\000\000\000\000\000" # Uses: 2703
"\200\000\000\000\000\000\000\000" # Uses: 2648
"\266\000\000\000\000\000\000\000" # Uses: 2554
"\371\377\377\377\377\377\377\177" # Uses: 2418
"\001\000\000\000\000\000\000\012" # Uses: 2502
"\000\000\000\000\000\000\001\000" # Uses: 2498
"#\000\000\000\000\000\000\000" # Uses: 2411
"\000\000\000\000\000\000\000\007" # Uses: 2145
"\377\002" # Uses: 2148
"\201\000\000\000\000\000\000\000" # Uses: 2190
"UUUUUUUU" # Uses: 2131
"\001\004\000\000\000\000\000\000" # Uses: 1888
"\377\377\377\377\377\377\377\004" # Uses: 1979
"\000\000\000\000\000\000\000\006" # Uses: 1954
"\377\377\377\377\377\377\000\000" # Uses: 1792
"\034\000\000\000\000\000\000\000" # Uses: 1615
"4\000\000\000\000\000\000\000" # Uses: 1492
"\377\377\377\377\377\377\377'" # Uses: 1240
"\001\000\000\000\000\000\000\006" # Uses: 1199
"@\000\000\000\000\000\000\000" # Uses: 1056
"\377\377\377\377\377\377\377\026" # Uses: 1075
"\000\002\000\000\000\000\000\000" # Uses: 870
"\001\000\000\000\000\000\006\303" # Uses: 746
"\000\000\000\000\000\000\000\002" # Uses: 342
"\001\000\000\000\000\000\000^" # Uses: 292
"\001\000\000\000\000\000\0006" # Uses: 97
"\377\377\377\377\377\377\377\002" # Uses: 11
###### End of recommended dictionary. ######
Done 10301722 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/nsswitch_reader -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/nsswitch_reader/ -max_total_time=120 -dict=dict/nsswitch_reader.dict /tmp/tmp.gPd4NcgfUT corpus/nsswitch_reader`
```

## ocsp
command: cargo fuzz run -s none ocsp /tmp/tmp.Qyp3oB7gn9 corpus/ocsp -- -max_total_time=120
exit: 0
seconds: 121
```
"\021\000\000 " # Uses: 3417
"0!0\011\006\005+\016\003\002\032\005\000\004\024\013?\236y\267bF\257\024\366\016\022\035t\036\312\364\237\255\336" # Uses: 3203
"\000\001" # Uses: 3345
"\376\377\377\374" # Uses: 3394
"\010\001" # Uses: 3337
"\004\000\000\000\000\000\000\000" # Uses: 3330
" \000\000\020" # Uses: 3181
"\000\000\000\000\000\000\002<" # Uses: 3177
"0!0\011\006\005+\016\003\002\032\005\000\004\024\227\305\207D+p8DI\300hX\363\316j5\304\012\235j" # Uses: 3120
"\205\005\000\000\000\000\000\000" # Uses: 3202
"U\035\017" # Uses: 3113
"\000\000\000\004" # Uses: 3125
"\001\000\000\000\000\000\000\020" # Uses: 3144
"U\035\023" # Uses: 3085
"\001\000\000\200" # Uses: 2987
"\002\000\000\000" # Uses: 2986
"\000\000\000\240" # Uses: 2848
"\377\377\377\377\377\377\000\200" # Uses: 2953
"0!0\011\006\005+\016\003\002\032\005\000\004\024\230\325\362\346\342-\314\360\023\037!\221\341\237\201**g]\304" # Uses: 2885
"4\007" # Uses: 2920
"\000\000\000\021" # Uses: 2945
"\377\377\377\377\377\000\311>" # Uses: 2828
"\001\000\000\000\000\000\0002" # Uses: 2862
"\004\005\000\000\000\000\000\000" # Uses: 2830
"\012\000" # Uses: 2836
"\313|\214\276\034\250L\221\247\016~\021\020\274\310U]x\315\234" # Uses: 2951
"\377\377\377\377\377\377\006B" # Uses: 3021
"\000\000\000\000\000\000\000\004" # Uses: 2875
"\212\000\000\000\000\000\000\000" # Uses: 2759
"\377\177" # Uses: 2733
"\377\377\377\377\377\032Q\216" # Uses: 2742
"\000\014" # Uses: 2757
"\263\001\000\000\000\000\000\000" # Uses: 2567
"\376\377\377\377" # Uses: 2587
"\011\000\000\000\000\000\000\000" # Uses: 2542
"\001\000\000\000\000\000\000\\" # Uses: 2634
"010\015\006\011`\206H\001e\003\004\002\001\005\000\004 \365W\351\223\2658'%\311\241\237]\212\250\013\251+Q\"\"\2751G\220\270@\333\310myLx" # Uses: 2422
"U\035 " # Uses: 2535
"\001\255" # Uses: 2386
"\003\000\000\000" # Uses: 2412
"\353\377\377\377" # Uses: 2361
"\012\000\000\000\000\000\000\000" # Uses: 2445
"\006\000\000\000" # Uses: 2200
"[c\021\035\205X\015JR\326\021p\327>\253N\371X~\252" # Uses: 2255
"\377\014" # Uses: 2190
"\037\000" # Uses: 2070
"\253\252\252\252\252\252\252\002" # Uses: 2104
"\001\000\000\000\000\000\000\014" # Uses: 1869
"\001\010" # Uses: 1802
"\030\000" # Uses: 1788
"\022\000\000\000\000\000\000\000" # Uses: 1809
"\010\000\000\000\000\000\000\000" # Uses: 1768
"\005\000\000\000" # Uses: 1707
"v\001\000\000\000\000\000\000" # Uses: 1572
":\330\000\000\000\000\000\000" # Uses: 1569
"\001\000\000\000\000\000\2304" # Uses: 1571
"\000\000\000\011" # Uses: 1552
"\036\000\000\000\000\000\000\000" # Uses: 1340
"\002\011" # Uses: 1358
"\000\000\000\000\000\000\001 " # Uses: 1261
"\377\377\377\013" # Uses: 1238
"7\007\000\000\000\000\000\000" # Uses: 1140
"\377\377\377\377\377\377\377\012" # Uses: 996
"\246\010\000\000\000\000\000\000" # Uses: 957
"\260\002\000\000\000\000\000\000" # Uses: 843
"\177b\010\000\000\000\000\000" # Uses: 841
"\256\001\000\000" # Uses: 759
"\377\377\377\377\377\377\000\271" # Uses: 705
"\377\026" # Uses: 698
"\376\320" # Uses: 653
"\001\000\001\313" # Uses: 430
"\001\000\000\000\000\000\001\001" # Uses: 409
"4\\\262\213\035\214\335l\277\370\365\314\364e!\350z\215\363\221" # Uses: 394
"!\000\000\000\000\000\000\000" # Uses: 286
"\377\377\377\035" # Uses: 268
"\001\000\000\000\000\000\002." # Uses: 186
"2\007" # Uses: 169
"\001\373" # Uses: 111
###### End of recommended dictionary. ######
Done 9789357 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/ocsp -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/ocsp/ -max_total_time=120 /tmp/tmp.Qyp3oB7gn9 corpus/ocsp`
```

## parse_certificate
command: cargo fuzz run -s none parse_certificate /tmp/tmp.7yGRbUFaGp corpus/parse_certificate -- -max_total_time=120
exit: 0
seconds: 122
```
"\370\377\377\377\377\377\377\177" # Uses: 20958
"\001\000" # Uses: 21652
"\001\000\000\000\000\000\001\024" # Uses: 20908
"\000\000\000\000\000\000\000B" # Uses: 21125
"\001\000\000\000\015\237\226\333" # Uses: 20858
"U\035%" # Uses: 21515
"+\004\001" # Uses: 21592
"\201\000" # Uses: 21631
"\003\000" # Uses: 21466
"\201\000\000\002" # Uses: 21493
"\373\377\377\377" # Uses: 21044
"\013\000\000\000" # Uses: 21461
"\000\000\000\000\000\000\000\223" # Uses: 20834
"+\006\001" # Uses: 21666
"\377\377\377\377\377\377\377\007" # Uses: 20680
"\004\000\000\000" # Uses: 21112
"\371\377\377\377\377\377\377\177" # Uses: 20634
"\001\000\000\000\000\000\001\200" # Uses: 20527
"\013\000\000\200" # Uses: 20981
"\012\000\000\000" # Uses: 21001
"U\035\023" # Uses: 21125
"2\000\000\000\000\000\000\000" # Uses: 20760
"U\035\011" # Uses: 21551
"VUUUUUU\001" # Uses: 20813
"U\035\027" # Uses: 21268
"\200\000\000\010" # Uses: 21185
"\000\000\000\000\000\000\000\007" # Uses: 20376
"\001\000\000\017" # Uses: 21115
"Us\037" # Uses: 21031
"\005\000\000\000" # Uses: 20921
"\377\377\377\377\377\377\377\177" # Uses: 20376
"\201\000\000\001" # Uses: 21208
"\001\027" # Uses: 21317
"UUUUUUU\001" # Uses: 20412
"`\000\000\031" # Uses: 20912
"@\035\023" # Uses: 21050
"=\035\016" # Uses: 20494
"\001\000\000\000\000\000\000\016" # Uses: 19743
"TUUUUUU\001" # Uses: 19860
"\001\000\000\000\000\000\000\013" # Uses: 19375
"\301\010\000\000\000\000\000\000" # Uses: 19618
"a\000\000\021" # Uses: 20505
"\001\000\037" # Uses: 20162
"'\000\000\000\000\000\000\000" # Uses: 19492
"~\002\000\000\000\000\000\000" # Uses: 19331
"\377\377\377\377\377\377\0047" # Uses: 19370
"\000\000\000\026" # Uses: 19895
"1\000\000\000\000\000\000\000" # Uses: 18936
"\030\000" # Uses: 19537
"\001\000\000\200" # Uses: 18847
"\377\377\377\377\377\377\377\003" # Uses: 18302
"\015\000" # Uses: 18704
"!\000\000\020" # Uses: 17839
"U\035\005" # Uses: 17463
"\010\002\000\000\000\000\000\000" # Uses: 17032
"\013\000\000\000\000\000\000\000" # Uses: 16945
"\000\000\000\000\015\237\333\313" # Uses: 16101
"\376\377\377\373" # Uses: 16518
"\201\000\000\004" # Uses: 15582
"~\377\377\377\377\377\377\370" # Uses: 14753
"\377\377\377\002" # Uses: 14490
"\002\000\000\000\000\000\000\000" # Uses: 13776
"\000\000\000\000\000\000\000\015" # Uses: 13119
"+\006\001\005\005\007\001\001" # Uses: 13147
"\200\000\000\000\000\000\000\000" # Uses: 13308
"\377\377\377\377\377\377\377\025" # Uses: 13019
"\001\000\000\007" # Uses: 13165
"+\006\001\004\001\2027\025" # Uses: 12419
"5\000\000\000\000\000\000\000" # Uses: 12208
"\030\000\000\300" # Uses: 11177
"/\035 " # Uses: 11281
"\252\252\252\252\252\252\252\002" # Uses: 7419
"\377\377\377\001" # Uses: 7490
"\273\001" # Uses: 6259
"\375\377\377\377" # Uses: 4392
"\001\000\000\000\000\000\000\002" # Uses: 3453
"\000\016" # Uses: 3129
"\377\377" # Uses: 1997
###### End of recommended dictionary. ######
Done 30141769 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_certificate/ -max_total_time=120 /tmp/tmp.7yGRbUFaGp corpus/parse_certificate`
```

## parse_name
command: cargo fuzz run -s none parse_name /tmp/tmp.VZPxQnAaOP corpus/parse_name -- -max_total_time=120
exit: 0
seconds: 121
```
#26982678	REDUCE cov: 414 ft: 2022 corp: 523/121Kb lim: 4096 exec/s: 232609 rss: 42Mb L: 1094/2187 MS: 2 ChangeByte-EraseBytes-
#27290914	REDUCE cov: 414 ft: 2022 corp: 523/121Kb lim: 4096 exec/s: 233255 rss: 42Mb L: 160/2187 MS: 1 EraseBytes-
#28066379	DONE   cov: 414 ft: 2022 corp: 523/121Kb lim: 4096 exec/s: 231953 rss: 42Mb
###### Recommended dictionary. ######
"\026\000\000\000" # Uses: 35044
"\037\000\000\020" # Uses: 35327
"\377\377\377\377\377\377\377\003" # Uses: 35394
"\377S" # Uses: 35337
"\020\000\000\000\000\000\000\000" # Uses: 35486
"\377\377\377\377\377\377\377\201" # Uses: 35378
"\377\377\377\377\377\377\377J" # Uses: 35321
"\310\000\000\000\000\000\000\000" # Uses: 35190
"R\000\000\000" # Uses: 35126
"\377\377\377\377\377\377\377\211" # Uses: 35016
"\000\024" # Uses: 35522
"\005\000\000\000\000\000\000\000" # Uses: 35286
"\376\376" # Uses: 35656
"\000\000\000\000\000\000\000\002" # Uses: 35643
"\201\000" # Uses: 35579
"\317\375" # Uses: 35281
"\001\000\000\000\000\000\000?" # Uses: 35207
"\252\252\252\252\252\252\252\012" # Uses: 35290
"\001\000\000\200" # Uses: 35516
"\001\000\000\000\000\000\000\010" # Uses: 35296
"\001\000\000\000\000\000\000\177" # Uses: 35033
"#\000\000\000\000\000\000\000" # Uses: 35493
"\001\000\375\320" # Uses: 35193
"\001\000\000\000\000\000\000\004" # Uses: 34897
"\375\320" # Uses: 35241
"\320\000\000\000\000\000\000\000" # Uses: 35077
"\376\377\377\377\377\377\377\377" # Uses: 35182
"\000g" # Uses: 35094
"\000\200" # Uses: 35376
"\000\252" # Uses: 35527
"\001\000\000k" # Uses: 35125
"\010\000\000\000\000\000\000\000" # Uses: 34959
"\377\377\377\377\377\377\377\376" # Uses: 35079
"\001\000\000\000\000\000\000\000" # Uses: 35039
"\001\000\000\000\000\000\000\007" # Uses: 34846
"\007\000" # Uses: 34955
"\377\377\377\377\377\377\377\377" # Uses: 35219
"!\000\000\020" # Uses: 34869
"\001\000\000\000\000\000\000\013" # Uses: 34424
"\377\377\377\377\377\377\377\004" # Uses: 34892
"!\000\000\021" # Uses: 34833
"\376\320" # Uses: 34799
"\011\001\000\000\000\000\000\000" # Uses: 34527
"\000\000\000v" # Uses: 34798
"\031\000\000\000" # Uses: 34578
"h\000\000\000" # Uses: 34808
"\007\000\000\000\000\000\000\000" # Uses: 34868
"\001\200" # Uses: 34549
"\376\377\377\377" # Uses: 34440
"\320\375\000\000" # Uses: 34065
"\000\000\001\202" # Uses: 33980
"\201\000\000\000" # Uses: 34245
"\200\000" # Uses: 34086
",\000\000\000" # Uses: 33889
"\304\000\000\000\000\000\000\000" # Uses: 33785
"\253\252\252\252\252\252\252\012" # Uses: 33282
"\0023333333" # Uses: 33215
"\000\000\000\010" # Uses: 33329
"\317\000\000\000\000\000\000\000" # Uses: 32709
"\000\000\000\000\000\000\000\000" # Uses: 32229
"\376\377" # Uses: 31473
"\277\000\000\013" # Uses: 30692
"\001\000\000\000\000\000\0234" # Uses: 28803
"\000\000\000\000\000\000\000%" # Uses: 28436
"\001\000\000\000" # Uses: 28376
"\376\377\000\000" # Uses: 28672
"\000\000\000\000\000\000\000\004" # Uses: 28471
"|\001\000\000\000\000\000\000" # Uses: 28263
"\000\000\000\000\000\000\001\235" # Uses: 27256
"\022\000\000\000" # Uses: 27182
"\000\000\000\021" # Uses: 26183
"\001\020" # Uses: 25671
"\277\000" # Uses: 21215
"\212\000\000\000\000\000\000\000" # Uses: 18809
###### End of recommended dictionary. ######
Done 28066379 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parse_name -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parse_name/ -max_total_time=120 /tmp/tmp.VZPxQnAaOP corpus/parse_name`
```

## parsed_certificate
command: cargo fuzz run -s none parsed_certificate /tmp/tmp.4kq8gU7Jem corpus/parsed_certificate -- -max_total_time=120
exit: 0
seconds: 121
```
"\001\000\000\000\000\000\000\002" # Uses: 23929
"*\203\010\214\234\036\001\002\002\001" # Uses: 23963
"\377\377" # Uses: 24095
"\376\377\377\377\377\377\377\377" # Uses: 23951
"U\035\011" # Uses: 23782
"+\006\001\004\001\2027\025\012" # Uses: 24047
"\377\177" # Uses: 24052
"U\035\036" # Uses: 24112
"U\035 " # Uses: 24158
"\000UUUUUUU" # Uses: 24100
"\333\203\010\214\233\033d\207\005\001" # Uses: 23839
"\001\000\000\200" # Uses: 23872
"\001\000\000\000\000\000\000E" # Uses: 23638
"U\035'" # Uses: 24122
"\024\000\000\000" # Uses: 23808
"\201\000" # Uses: 23831
"\000\000\001\317" # Uses: 23765
"U\0356" # Uses: 23502
"U\035#" # Uses: 23706
"U\035\021" # Uses: 23827
"\000\000\000\375" # Uses: 23530
"U\035%" # Uses: 23571
"\014\000" # Uses: 23852
"\376\377\377\377\377\377\377\007" # Uses: 23744
"\011\000\000\000\000\000\000\000" # Uses: 23742
"U\035$" # Uses: 23936
"\000\000\000\000" # Uses: 23666
"\177\377\377\377\377\377\377\370" # Uses: 23537
"U\035\017" # Uses: 24074
"\015\000\000`" # Uses: 23712
"\377\377\377\377" # Uses: 23549
"\001\000" # Uses: 23722
"\210\000" # Uses: 23787
"*\203\010\214\233\033d\207\005\001" # Uses: 23704
"'\000\000\000\000\000\000\000" # Uses: 23534
"\026\000\000\000" # Uses: 23587
"\007\000\000\000\000\000\000\000" # Uses: 23989
"\374\377\377\377" # Uses: 23784
"\000\000\000\000\000\000\000\004" # Uses: 23419
"\377\377\377\377\377\377\377\001" # Uses: 23725
"W\035\023" # Uses: 23844
"Q\035\023" # Uses: 23515
"\002\000\000\000\000\000\000\000" # Uses: 23647
"\377\005" # Uses: 23032
"U\030\016" # Uses: 23112
"+\006\001" # Uses: 23298
"\200\000\000\000" # Uses: 22791
"+\006\001\004\001\375R\002\005\001" # Uses: 22597
" \000\000\020" # Uses: 22896
"+\006\001\004\001\2023\025" # Uses: 22383
"\221\000\000\000\000\000\000\000" # Uses: 22389
"\377\377(\351\220O\014\246" # Uses: 22473
"\377\377\377\377\377\377\000>" # Uses: 22143
"\001\000\000\000\000\000\000#" # Uses: 22452
"U\035\016" # Uses: 22318
"*\212\010\214\233\033d\207\005\001" # Uses: 22082
"\377\377\377\377\377\377\377," # Uses: 21809
"\262\005\000\000\000\000\000\000" # Uses: 21708
"\377\377\000\314" # Uses: 21662
"U\035\037" # Uses: 21814
"\000\000\000\000\000\000\000\024" # Uses: 20885
"\200\000\000\017" # Uses: 21236
"\377\377\377\376" # Uses: 21064
"\377\377\377\377\377\377\377\222" # Uses: 20897
"\376\377\377\377" # Uses: 20990
"\001\000\002U" # Uses: 20540
"\000(" # Uses: 20206
"\001\000\000\010" # Uses: 19128
"\200\000\000\002" # Uses: 18511
"\017\000\000 " # Uses: 18286
"\034\034" # Uses: 18443
"\023\001\000\000\000\000\000\000" # Uses: 18088
"u\004\000\000" # Uses: 17631
"\377\377\377\025" # Uses: 17555
"\377\377\000\371" # Uses: 17584
"\006\000" # Uses: 17129
"\001\020" # Uses: 15021
"\001\000\375\320" # Uses: 1877
###### End of recommended dictionary. ######
Done 23419999 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/parsed_certificate -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/parsed_certificate/ -max_total_time=120 /tmp/tmp.4kq8gU7Jem corpus/parsed_certificate`
```

