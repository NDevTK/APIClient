# net_stack fuzz smoke
runner: Linux X64 (ubuntu26 20261129.15.1)
revision: 96311c982b6b9e28d2a0dc3f238aa0eaa4a8c926
run: https://github.com/NDevTK/APIClient/actions/runs/47623418281 attempt 1

## cargo-fuzz
command: cargo install cargo-fuzz --version 0.13.2 --locked
exit: 0
seconds: 16
```
  Downloaded thiserror v2.0.18
  Downloaded toml_datetime v1.1.1+spec-1.1.0
  Downloaded toml_writer v1.1.1+spec-1.1.0
  Downloaded quote v1.0.45
  Downloaded toml_parser v1.1.2+spec-1.1.0
  Downloaded serde_core v1.0.228
  Downloaded unicode-ident v1.0.24
  Downloaded serde_derive v1.0.228
  Downloaded tempfile v3.27.0
  Downloaded toml v1.1.2+spec-1.1.0
  Downloaded hashbrown v0.17.1
  Downloaded memchr v2.8.0
  Downloaded rayon-core v1.13.0
  Downloaded serde v1.0.228
  Downloaded clap_builder v4.6.0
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
   Compiling thiserror v2.0.18
   Compiling colorchoice v1.0.5
   Compiling rayon-core v1.13.0
   Compiling serde v1.0.228
   Compiling getrandom v0.4.2
   Compiling camino v1.2.2
   Compiling rustix v1.1.4
   Compiling serde_json v1.0.150
   Compiling is_terminal_polyfill v1.70.2
   Compiling anstyle v1.0.14
   Compiling anstyle-query v1.1.5
   Compiling anstream v1.0.0
   Compiling crossbeam-deque v0.8.6
   Compiling semver v1.0.28
   Compiling anyhow v1.0.102
   Compiling heck v0.5.0
   Compiling current_platform v0.2.0
   Compiling strsim v0.11.1
   Compiling cfg-if v1.0.4
   Compiling itoa v1.0.18
   Compiling clap_lex v1.1.0
   Compiling winnow v1.0.3
   Compiling bitflags v2.11.1
   Compiling linux-raw-sys v0.12.1
   Compiling memchr v2.8.0
   Compiling toml_parser v1.1.2+spec-1.1.0
   Compiling thiserror-impl v2.0.18
   Compiling serde_derive v1.0.228
   Compiling clap_derive v4.6.1
   Compiling clap_builder v4.6.0
   Compiling cargo-platform v0.3.3
   Compiling toml_datetime v1.1.1+spec-1.1.0
   Compiling serde_spanned v1.1.1
   Compiling toml_writer v1.1.1+spec-1.1.0
   Compiling either v1.16.0
   Compiling once_cell v1.21.4
   Compiling fastrand v2.4.1
   Compiling toml v1.1.2+spec-1.1.0
   Compiling rayon v1.12.0
   Compiling clap v4.6.1
   Compiling tempfile v3.27.0
   Compiling cargo_metadata v0.23.1
   Compiling rustc_version v0.4.1
   Compiling num_cpus v1.17.0
   Compiling cargo-fuzz v0.13.2
    Finished `release` profile [optimized] target(s) in 16.23s
  Installing /home/runner/.cargo/bin/cargo-fuzz
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

## server_hello
command: cargo fuzz run -s none server_hello /tmp/tmp.DDjYOoMxHR corpus/server_hello -- -max_total_time=120
exit: 0
seconds: 149
```
   Compiling autocfg v1.5.1
   Compiling hybrid-array v0.4.15
   Compiling rustc_version v0.4.1
   Compiling num-traits v0.2.19
   Compiling cpubits v0.1.1
   Compiling curve25519-dalek v5.1.0
   Compiling syn v2.0.119
   Compiling keccak v0.2.2
   Compiling shlex v2.0.1
   Compiling sponge-cursor v0.1.0
   Compiling find-msvc-tools v0.1.17
   Compiling crypto-common v0.2.2
   Compiling block-buffer v0.12.1
   Compiling inout v0.2.6
   Compiling jobserver v0.1.35
   Compiling digest v0.11.3
   Compiling universal-hash v0.6.1
   Compiling cipher v0.5.2
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling cc v1.13.0
   Compiling getrandom v0.4.3
   Compiling subtle v2.6.1
   Compiling ghash v0.6.0
   Compiling aes v0.9.4
   Compiling chacha20 v0.10.2
   Compiling ctr v0.10.1
   Compiling module-lattice v0.2.4
   Compiling poly1305 v0.9.1
   Compiling shake v0.1.0
   Compiling hmac v0.13.0
   Compiling sha3 v0.12.0
   Compiling kem v0.3.0
   Compiling ml-kem v0.3.4
   Compiling curve25519-dalek-derive v0.1.1
   Compiling libfuzzer-sys v0.4.13
   Compiling hkdf v0.13.0
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling sha2 v0.11.3
   Compiling arbitrary v1.5.0
   Compiling x25519-dalek v3.0.0
   Compiling apiclient-net-stack v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack)
   Compiling apiclient-net-stack-fuzz v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack/fuzz)
    Finished `release` profile [optimized + debuginfo] target(s) in 27.27s
    Finished `release` profile [optimized + debuginfo] target(s) in 0.02s
     Running `target/x86_64-unknown-linux-gnu/release/server_hello -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/server_hello/ -max_total_time=120 /tmp/tmp.DDjYOoMxHR corpus/server_hello`
WARNING: Failed to find function "__sanitizer_acquire_crash_state".
WARNING: Failed to find function "__sanitizer_print_stack_trace".
WARNING: Failed to find function "__sanitizer_set_death_callback".
INFO: Running with entropic power schedule (0xFF, 100).
INFO: Seed: 2654478115
INFO: Loaded 1 modules   (1653 inline 8-bit counters): 1653 [0x634b09a84158, 0x634b09a847cd), 
INFO: Loaded 1 PC tables (1653 PCs): 1653 [0x634b09a847d0,0x634b09a8af20), 
INFO:        0 files found in /tmp/tmp.DDjYOoMxHR
INFO:       29 files found in corpus/server_hello
INFO: -max_len is not provided; libFuzzer will not generate inputs larger than 4096 bytes
INFO: seed corpus: files: 29 min: 1b max: 86b total: 1479b rss: 34Mb
#30	INITED cov: 324 ft: 367 corp: 28/1438b exec/s: 0 rss: 34Mb
#390	REDUCE cov: 324 ft: 367 corp: 28/1437b lim: 86 exec/s: 0 rss: 34Mb L: 36/86 MS: 5 InsertByte-InsertByte-ShuffleBytes-EraseBytes-CMP- DE: "\377N\017:"-
#524288	pulse  cov: 324 ft: 367 corp: 28/1437b lim: 4096 exec/s: 262144 rss: 34Mb
#994583	REDUCE cov: 324 ft: 367 corp: 28/1435b lim: 4096 exec/s: 248645 rss: 34Mb L: 56/86 MS: 3 ShuffleBytes-ChangeBit-EraseBytes-
#1048576	pulse  cov: 324 ft: 367 corp: 28/1435b lim: 4096 exec/s: 262144 rss: 34Mb
#2097152	pulse  cov: 324 ft: 367 corp: 28/1435b lim: 4096 exec/s: 233016 rss: 34Mb
#4194304	pulse  cov: 324 ft: 367 corp: 28/1435b lim: 4096 exec/s: 209715 rss: 34Mb
#7357020	NEW    cov: 324 ft: 368 corp: 29/1568b lim: 4096 exec/s: 210200 rss: 34Mb L: 133/133 MS: 2 InsertRepeatedBytes-CMP- DE: "\000\000\000\000\000\000\000]"-
#8388608	pulse  cov: 324 ft: 368 corp: 29/1568b lim: 4096 exec/s: 215092 rss: 34Mb
#8726257	NEW    cov: 324 ft: 369 corp: 30/1774b lim: 4096 exec/s: 218156 rss: 34Mb L: 206/206 MS: 2 CopyPart-CMP- DE: "\246\000\000\000\000\000\000\000"-
#11020715	REDUCE cov: 324 ft: 369 corp: 30/1773b lim: 4096 exec/s: 229598 rss: 34Mb L: 83/206 MS: 3 ShuffleBytes-ChangeByte-EraseBytes-
#11262286	NEW    cov: 325 ft: 370 corp: 31/1859b lim: 4096 exec/s: 229842 rss: 34Mb L: 86/206 MS: 1 CrossOver-
#12889374	REDUCE cov: 325 ft: 370 corp: 31/1840b lim: 4096 exec/s: 192378 rss: 34Mb L: 187/187 MS: 3 EraseBytes-ChangeByte-CMP- DE: "\001\000\000\000\000\000\000\223"-
#16777216	pulse  cov: 325 ft: 370 corp: 31/1840b lim: 4096 exec/s: 159783 rss: 34Mb
#18432264	DONE   cov: 325 ft: 370 corp: 31/1840b lim: 4096 exec/s: 152332 rss: 34Mb
###### Recommended dictionary. ######
"\377N\017:" # Uses: 969106
"\000\000\000\000\000\000\000]" # Uses: 309634
"\246\000\000\000\000\000\000\000" # Uses: 248168
"\001\000\000\000\000\000\000\223" # Uses: 124250
###### End of recommended dictionary. ######
Done 18432264 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/server_hello -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/server_hello/ -max_total_time=120 /tmp/tmp.DDjYOoMxHR corpus/server_hello`
```

## tls_record
command: cargo fuzz run -s none tls_record /tmp/tmp.2gkPdnapJP corpus/tls_record -- -max_total_time=120
exit: 0
seconds: 121
```
#3689290	REDUCE cov: 357 ft: 1565 corp: 236/169Kb lim: 17418 exec/s: 69609 rss: 34Mb L: 43/17414 MS: 1 EraseBytes-
#3765579	NEW    cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 68465 rss: 34Mb L: 34/17414 MS: 4 ChangeByte-ChangeBit-ChangeBinInt-CopyPart-
#3771585	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 68574 rss: 34Mb L: 2762/17414 MS: 1 EraseBytes-
#3844081	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 67440 rss: 34Mb L: 226/17414 MS: 1 EraseBytes-
#3864022	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 67789 rss: 34Mb L: 218/17414 MS: 1 EraseBytes-
#3903439	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 67300 rss: 34Mb L: 23/17414 MS: 1 EraseBytes-
#3908705	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 67391 rss: 34Mb L: 2194/17414 MS: 1 CrossOver-
#3929787	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 66606 rss: 34Mb L: 17/17414 MS: 2 ChangeBinInt-EraseBytes-
#3946798	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 66894 rss: 34Mb L: 885/17414 MS: 1 EraseBytes-
#3965974	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 66099 rss: 34Mb L: 170/17414 MS: 1 EraseBytes-
#4003960	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 66732 rss: 34Mb L: 2911/17414 MS: 1 EraseBytes-
#4150798	REDUCE cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 64856 rss: 34Mb L: 246/17414 MS: 3 ChangeBit-CopyPart-EraseBytes-
#4194304	pulse  cov: 357 ft: 1566 corp: 237/169Kb lim: 17418 exec/s: 64527 rss: 34Mb
#4199561	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 64608 rss: 34Mb L: 3157/17414 MS: 3 ChangeBit-CMP-CrossOver- DE: "\377\377\377\377\377\377\377\027"-
#4236367	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 65174 rss: 34Mb L: 868/17414 MS: 1 EraseBytes-
#4243715	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 64298 rss: 34Mb L: 458/17414 MS: 3 ChangeBinInt-ChangeASCIIInt-EraseBytes-
#4372806	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 64305 rss: 34Mb L: 2183/17414 MS: 1 EraseBytes-
#4377177	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 64370 rss: 34Mb L: 854/17414 MS: 1 EraseBytes-
#4428379	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 64179 rss: 34Mb L: 162/17414 MS: 1 EraseBytes-
#4479725	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 63996 rss: 34Mb L: 2759/17414 MS: 1 EraseBytes-
#4505986	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 63464 rss: 34Mb L: 1548/17414 MS: 1 EraseBytes-
#4529152	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 63790 rss: 34Mb L: 476/17414 MS: 1 EraseBytes-
#4590573	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 62884 rss: 34Mb L: 412/17414 MS: 1 EraseBytes-
#4603544	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 63062 rss: 34Mb L: 834/17414 MS: 1 EraseBytes-
#4634615	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 63487 rss: 34Mb L: 105/17414 MS: 1 EraseBytes-
#4852066	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 62205 rss: 34Mb L: 2175/17414 MS: 1 EraseBytes-
#4895512	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 62762 rss: 34Mb L: 103/17414 MS: 1 EraseBytes-
#4899950	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 62024 rss: 34Mb L: 638/17414 MS: 2 PersAutoDict-EraseBytes- DE: "\000\000\000\000\000\000\000\002"-
#4900071	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 62026 rss: 34Mb L: 15/17414 MS: 1 EraseBytes-
#5107093	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 61531 rss: 34Mb L: 35/17414 MS: 2 ShuffleBytes-EraseBytes-
#5310359	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 61038 rss: 34Mb L: 34/17414 MS: 1 EraseBytes-
#5336978	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 61344 rss: 34Mb L: 831/17414 MS: 3 ChangeBit-ChangeBinInt-EraseBytes-
#5340644	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 61386 rss: 34Mb L: 2037/17414 MS: 1 EraseBytes-
#5350110	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 61495 rss: 34Mb L: 154/17414 MS: 1 EraseBytes-
#5486466	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60960 rss: 34Mb L: 33/17414 MS: 1 EraseBytes-
#5616892	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 61053 rss: 34Mb L: 87/17414 MS: 1 EraseBytes-
#5630163	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60539 rss: 34Mb L: 26/17414 MS: 1 EraseBytes-
#5634209	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60582 rss: 34Mb L: 469/17414 MS: 1 EraseBytes-
#5819150	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60616 rss: 34Mb L: 14/17414 MS: 1 EraseBytes-
#5908381	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60289 rss: 34Mb L: 2324/17414 MS: 1 EraseBytes-
#6004554	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60045 rss: 34Mb L: 9519/17414 MS: 3 ChangeASCIIInt-ShuffleBytes-EraseBytes-
#6066455	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60063 rss: 34Mb L: 210/17414 MS: 1 EraseBytes-
#6136611	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 60162 rss: 34Mb L: 86/17414 MS: 1 EraseBytes-
#6158907	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59795 rss: 34Mb L: 398/17414 MS: 1 EraseBytes-
#6168988	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59893 rss: 34Mb L: 4469/17414 MS: 1 EraseBytes-
#6174459	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59946 rss: 34Mb L: 552/17414 MS: 1 EraseBytes-
#6199421	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59609 rss: 34Mb L: 544/17414 MS: 2 ShuffleBytes-EraseBytes-
#6308027	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59509 rss: 34Mb L: 528/17414 MS: 1 EraseBytes-
#6321718	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59638 rss: 34Mb L: 2015/17414 MS: 1 EraseBytes-
#6370966	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59541 rss: 34Mb L: 447/17414 MS: 1 EraseBytes-
#6394587	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59762 rss: 34Mb L: 1539/17414 MS: 1 EraseBytes-
#6448058	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59704 rss: 34Mb L: 2903/17414 MS: 1 EraseBytes-
#6589484	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59364 rss: 34Mb L: 2586/17414 MS: 1 EraseBytes-
#6624559	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59147 rss: 34Mb L: 893/17414 MS: 5 ChangeBinInt-ChangeByte-InsertRepeatedBytes-ShuffleBytes-EraseBytes-
#6636445	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59253 rss: 34Mb L: 202/17414 MS: 1 EraseBytes-
#6709242	REDUCE cov: 357 ft: 1567 corp: 238/172Kb lim: 17418 exec/s: 59373 rss: 34Mb L: 2471/17414 MS: 2 EraseBytes-PersAutoDict- DE: "0\255\347\370\324#\000\000"-
#6714714	NEW    cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 59422 rss: 34Mb L: 287/17414 MS: 2 CopyPart-CopyPart-
#6751670	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 59225 rss: 34Mb L: 441/17414 MS: 1 EraseBytes-
#6773936	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 59420 rss: 34Mb L: 33/17414 MS: 1 EraseBytes-
#6822787	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 59328 rss: 34Mb L: 1534/17414 MS: 1 EraseBytes-
#6862980	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 59163 rss: 34Mb L: 68/17414 MS: 3 CopyPart-EraseBytes-CopyPart-
#6889452	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 58884 rss: 34Mb L: 428/17414 MS: 2 ShuffleBytes-EraseBytes-
#6897952	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 58956 rss: 34Mb L: 46/17414 MS: 5 PersAutoDict-ShuffleBytes-PersAutoDict-ChangeByte-EraseBytes- DE: "\001\000\000\000"-"\001\000\000\000"-
#6911480	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 59072 rss: 34Mb L: 283/17414 MS: 3 InsertByte-InsertByte-EraseBytes-
#7090401	REDUCE cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 59086 rss: 34Mb L: 427/17414 MS: 1 EraseBytes-
#7106346	DONE   cov: 358 ft: 1570 corp: 239/172Kb lim: 17418 exec/s: 58730 rss: 34Mb
###### Recommended dictionary. ######
"\377\377\377\377\377\377\377\007" # Uses: 104307
"\000\002" # Uses: 84808
"\2747\350\370\324#\000\000" # Uses: 80827
"\006\000\000\000\000\000\000\000" # Uses: 60893
"\377\377\377\377\377\377\377\377" # Uses: 59639
"\000\000\000\000\000\000\000\002" # Uses: 58130
"\001\000\000\000\000\000\0129" # Uses: 57480
"\001\000\000\000" # Uses: 58492
"\000\000\000\000\000\000\001\200" # Uses: 36098
"0\255\347\370\324#\000\000" # Uses: 29944
"\377\377\377\377\377\377\377\027" # Uses: 25086
###### End of recommended dictionary. ######
Done 7106346 runs in 121 second(s)
```
ran:
```
     Running `target/x86_64-unknown-linux-gnu/release/tls_record -artifact_prefix=/home/runner/work/APIClient/APIClient/host/net_stack/fuzz/artifacts/tls_record/ -max_total_time=120 /tmp/tmp.2gkPdnapJP corpus/tls_record`
```

red steps: 0
