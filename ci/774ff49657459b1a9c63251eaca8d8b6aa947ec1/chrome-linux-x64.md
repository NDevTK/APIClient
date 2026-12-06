# followed Chrome on Linux
runner: Linux X64 (ubuntu26 20261129.15.1)
revision: 774ff49657459b1a9c63251eaca8d8b6aa947ec1
run: https://github.com/NDevTK/APIClient/actions/runs/47620900429 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.5 27 Jan 2026 (Library: OpenSSL 3.5.5 27 Jan 2026)
v22.23.5
```

## chrome for testing
command: bash -c testing/ci/chrome_for_testing.sh "$1" > "$1.path" && cat "$1.path" - /home/runner/work/_temp/chrome-for-testing
exit: 0
seconds: 4
```
/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome
```

## capture
command: node testing/wire_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome /home/runner/work/_temp/capture/chrome-linux-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 12
```
```

## platform row
command: node testing/followed_platform_row.mjs /home/runner/work/_temp/capture/chrome-linux-x64.jsonl
exit: 0
seconds: 0
```
{
  "linux-x86_64": {
    "userAgent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36",
    "platform": "Linux x86_64",
    "uaPlatform": "Linux",
    "platformVersion": "",
    "architecture": "x86",
    "bitness": "64",
    "model": "",
    "mobile": false,
    "formFactors": [
      "Desktop"
    ],
    "wow64": false
  }
}
vendor: "Google Inc."
```

## dns queries
command: node testing/dns_query_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 1
seconds: 1
```
chrome exited null loading https://example.com/
[2614:2614:1206/070358.964177:FATAL:content/browser/zygote_host/zygote_host_impl_linux.cc:130] No usable sandbox! If you are running on Ubuntu 23.10+ or another Linux distro that has disabled unprivileged user namespaces with AppArmor, see https://chromium.googlesource.com/chromium/src/+/main/docs/security/apparmor-userns-restrictions.md. Otherwise see https://chromium.googlesource.com/chromium/src/+/main/docs/linux/suid_sandbox_development.md for more information on developing with the (older) SUID sandbox. If you want to live dangerously and need an immediate workaround, you can try using --no-sandbox.
[1206/070358.969856:ERROR:third_party/crashpad/crashpad/util/file/file_io_posix.cc:145] open /sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq: No such file or directory (2)
[1206/070358.969889:ERROR:third_party/crashpad/crashpad/util/file/file_io_posix.cc:145] open /sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq: No such file or directory (2)
Received signal 6
#0 0x5a55dd8d7d73 (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0x6c19d72)
#1 0x5a55e29fd134 (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0xbd3f133)
#2 0x717f75647dd0 (/usr/lib/x86_64-linux-gnu/libc.so.6+0x47dcf)
#3 0x717f75647c9e (/usr/lib/x86_64-linux-gnu/libc.so.6+0x47c9d)
#4 0x717f756288ec (/usr/lib/x86_64-linux-gnu/libc.so.6+0x288eb)
#5 0x5a55e29f38e5 (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0xbd358e4)
#6 0x5a55e29b314d (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0xbcf514c)
#7 0x5a55e29b309d (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0xbcf509c)
#8 0x5a55dbe489ba (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0x518a9b9)
#9 0x5a55dce6d3f9 (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0x61af3f8)
#10 0x5a55dbffc0e8 (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0x533e0e7)
#11 0x5a55e1ec8ccf (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0xb20acce)
#12 0x5a55dd16809c (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0x64aa09b)
#13 0x5a55dd1673c0 (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0x64a93bf)
#14 0x717f7562a8c1 (/usr/lib/x86_64-linux-gnu/libc.so.6+0x2a8c0)
#15 0x717f7562a9d8 (/usr/lib/x86_64-linux-gnu/libc.so.6+0x2a9d7)
#16 0x5a55ddd129ca (/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome+0x70549c9)
  r8: 0000000000000016  r9: 0000000000000001 r10: 00003ac8000a8263 r11: 0000000000000246
 r12: 0000000000000006 r13: 00003ac8000a8000 r14: 0000000000000263 r15: 00007fff85b49a08
  di: 0000000000000a36  si: 0000000000000a36  bp: 00007fff85b49370  bx: 0000000000000a36
  dx: 0000000000000006  ax: 0000000000000000  cx: 0000717f756ae0cc  sp: 00007fff85b49330
  ip: 0000717f756ae0cc efl: 0000000000000246 cgf: 002b000000000033 erf: 0000000000000000
 trp: 0000000000000000 msk: 0000000000000000 cr2: 0000000000000000
[end of stack trace]

```
reasons:
```
```

red steps: 1
