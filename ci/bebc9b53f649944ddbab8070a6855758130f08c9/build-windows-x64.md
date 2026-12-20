# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: bebc9b53f649944ddbab8070a6855758130f08c9
run: https://github.com/NDevTK/APIClient/actions/runs/50675687743 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 2
```
info: syncing channel updates for 1.97.0-x86_64-pc-windows-msvc
info: latest update on 2026-07-09 for version 1.97.0 (2d8144b78 2026-07-07)
info: downloading 2 components
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: x86_64-pc-windows-msvc
release: 1.97.0
LLVM version: 22.1.6
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 101
seconds: 441
```
    |
151 |         AddressFamily::Ipv4 => libc::AF_INET,
    |                                      ^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AF_INET6` in crate `libc`
   --> net\src\host_resolver_system_task.rs:152:38
    |
152 |         AddressFamily::Ipv6 => libc::AF_INET6,
    |                                      ^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:154:28
    |
154 |     hints.ai_flags = libc::AI_ADDRCONFIG;
    |                            ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:156:34
    |
156 |         hints.ai_flags &= !libc::AI_ADDRCONFIG;
    |                                  ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_CANONNAME` in crate `libc`
   --> net\src\host_resolver_system_task.rs:159:33
    |
159 |         hints.ai_flags |= libc::AI_CANONNAME;
    |                                 ^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `SOCK_STREAM` in crate `libc`
   --> net\src\host_resolver_system_task.rs:162:31
    |
162 |     hints.ai_socktype = libc::SOCK_STREAM;
    |                               ^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
   --> net\src\host_resolver_system_task.rs:166:34
    |
166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
    |                                  ^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:166:70
    |
166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
    |                                                                      ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
   --> net\src\host_resolver_system_task.rs:174:37
    |
174 |             hints.ai_family = libc::AF_UNSPEC;
    |                                     ^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:177:35
    |
177 |         if hints.ai_flags & libc::AI_ADDRCONFIG != 0 {
    |                                   ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:178:38
    |
178 |             hints.ai_flags &= !libc::AI_ADDRCONFIG;
    |                                      ^^^^^^^^^^^^^ not found in `libc`

error[E0599]: no method named `as_bytes` found for struct `OsString` in the current scope
  --> net\src\dns_config_service_linux.rs:67:33
   |
67 |         .map(|(_, value)| value.as_bytes().to_vec())
   |                                 ^^^^^^^^
   |
help: there is a method `as_encoded_bytes` with a similar name
   |
67 |         .map(|(_, value)| value.as_encoded_bytes().to_vec())
   |                                    ++++++++

Some errors have detailed explanations: E0425, E0432, E0433, E0531, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `apiclient-net` (lib) due to 41 previous errors
warning: build failed, waiting for other jobs to finish...
warning: `apiclient-net-stack` (lib) generated 2 warnings (run `cargo fix --lib -p apiclient-net-stack` to apply 2 suggestions)
```
reasons:
```
407-   Compiling once_cell v1.21.4
408-   Compiling dpi v0.1.2
409-   Compiling url v2.5.8
410:error[E0433]: cannot find `unix` in `os`
411- --> net\src\dns_config_service_linux.rs:9:14
412-  |
413-9 | use std::os::unix::ffi::OsStrExt;
414-  |              ^^^^ could not find `unix` in `os`
415-  |
416-note: found an item that was configured out
417- --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:29:4
418-  |
419-  = note: the item is gated here
420-note: found an item that was configured out
421- --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:84:40
422-  |
423-  = note: the item is gated here
424-
425:error[E0432]: unresolved import `std::os::fd`
426- --> net\src\dns_config_service_linux.rs:8:14
427-  |
428-8 | use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
429-  |              ^^ could not find `fd` in `os`
430-  |
431-note: found an item that was configured out
432- --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:187:9
433- ::: /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:194:1
434-  |
435-  = note: the item is gated here
436-
437:error[E0425]: cannot find type `utsname` in crate `libc`
438-  --> net\src\dns_config_service_linux.rs:73:25
439-   |
440-73 |     let mut name: libc::utsname = unsafe { std::mem::zeroed() };
441-   |                         ^^^^^^^ not found in `libc`
442-
443:error[E0425]: cannot find function `uname` in crate `libc`
444-  --> net\src\dns_config_service_linux.rs:75:23
445-   |
446-75 |     if unsafe { libc::uname(&mut name) } != 0 {
447-   |                       ^^^^^ not found in `libc`
448-
449:error[E0425]: cannot find value `IFNAMSIZ` in crate `libc`
450-  --> net\src\dns_config_service_linux.rs:88:28
451-   |
452-88 |     if name.len() >= libc::IFNAMSIZ || name.contains(&0) {
453-   |                            ^^^^^^^^ not found in `libc`
454-
455:error[E0425]: cannot find value `AF_INET` in crate `libc`
456-  --> net\src\dns_config_service_linux.rs:92:42
457-   |
458-92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
459-   |                                          ^^^^^^^ not found in `libc`
460-
461:error[E0425]: cannot find value `SOCK_DGRAM` in crate `libc`
462-  --> net\src\dns_config_service_linux.rs:92:57
463-   |
464-92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
465-   |                                                         ^^^^^^^^^^ not found in `libc`
466-
467:error[E0425]: cannot find value `SOCK_CLOEXEC` in crate `libc`
468-  --> net\src\dns_config_service_linux.rs:92:76
469-   |
470-92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
471-   |                                                                            ^^^^^^^^^^^^ not found in `libc`
472-
473:error[E0425]: cannot find type `ifreq` in crate `libc`
474-  --> net\src\dns_config_service_linux.rs:99:28
475-   |
476-99 |     let mut request: libc::ifreq = unsafe { std::mem::zeroed() };
477-   |                            ^^^^^ not found in `libc`
478-
479:error[E0425]: cannot find function `ioctl` in crate `libc`
480-   --> net\src\dns_config_service_linux.rs:104:23
481-    |
482-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
483-    |                       ^^^^^ not found in `libc`
484-
485:error[E0425]: cannot find value `SIOCGIFINDEX` in crate `libc`
486-   --> net\src\dns_config_service_linux.rs:104:55
487-    |
488-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
489-    |                                                       ^^^^^^^^^^^^ not found in `libc`
490-
491:error[E0425]: cannot find type `addrinfo` in crate `libc`
492-  --> net\src\host_resolver_system_task.rs:28:20
493-   |
494-28 |     ai: *mut libc::addrinfo,
495-   |                    ^^^^^^^^ not found in `libc`
496-
497:error[E0425]: cannot find function `freeaddrinfo` in crate `libc`
498-  --> net\src\host_resolver_system_task.rs:34:24
499-   |
500-34 |         unsafe { libc::freeaddrinfo(self.ai) };
501-   |                        ^^^^^^^^^^^^ not found in `libc`
502-
503:error[E0425]: cannot find type `addrinfo` in crate `libc`
504-  --> net\src\host_resolver_system_task.rs:49:42
505-   |
506-49 |     pub fn get(host: &str, hints: &libc::addrinfo) -> AddressInfoAndResult {
507-   |                                          ^^^^^^^^ not found in `libc`
508-
509:error[E0425]: cannot find value `EAI_NONAME` in crate `libc`
510-  --> net\src\host_resolver_system_task.rs:57:56
511-   |
512-57 |             return failed(ERR_NAME_NOT_RESOLVED, libc::EAI_NONAME);
513-   |                                                        ^^^^^^^^^^ not found in `libc`
514-
515:error[E0425]: cannot find type `addrinfo` in crate `libc`
516-  --> net\src\host_resolver_system_task.rs:59:32
517-   |
518-59 |         let mut ai: *mut libc::addrinfo = std::ptr::null_mut();
519-   |                                ^^^^^^^^ not found in `libc`
520-
521:error[E0425]: cannot find function `getaddrinfo` in crate `libc`
522-  --> net\src\host_resolver_system_task.rs:63:28
523-   |
524-63 |             unsafe { libc::getaddrinfo(name.as_ptr(), std::ptr::null(), hints, &mut ai) };
525-   |                            ^^^^^^^^^^^ not found in `libc`
526-
527:error[E0425]: cannot find value `EAI_NONAME` in crate `libc`
528-  --> net\src\host_resolver_system_task.rs:65:46
529-   |
530-65 |             let error = if os_error != libc::EAI_NONAME && os_error != libc::EAI_NODATA {
531-   |                                              ^^^^^^^^^^ not found in `libc`
532-
533:error[E0425]: cannot find value `EAI_NODATA` in crate `libc`
534-   --> net\src\host_resolver_system_task.rs:65:78
535-    |
536- 65 |             let error = if os_error != libc::EAI_NONAME && os_error != libc::EAI_NODATA {
537-    |                                                                              ^^^^^^^^^^
538-    |
539-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\windows\mod.rs:216:1
540-    |
541-216 | pub const ENODATA: c_int = 120;
542-    | ------------------------ similarly named constant `ENODATA` defined here
543-    |
544-help: a constant with a similar name exists
545-    |
546- 65 -             let error = if os_error != libc::EAI_NONAME && os_error != libc::EAI_NODATA {
547- 65 +             let error = if os_error != libc::EAI_NONAME && os_error != libc::ENODATA {
548-    |
549-
550:error[E0425]: cannot find type `addrinfo` in crate `libc`
551-  --> net\src\host_resolver_system_task.rs:81:54
552-   |
553-81 |     fn entries(&self) -> impl Iterator<Item = &libc::addrinfo> {
554-   |                                                      ^^^^^^^^ not found in `libc`
555-
556:error[E0425]: cannot find type `addrinfo` in crate `libc`
557-   --> net\src\host_resolver_system_task.rs:120:28
558-    |
559-120 | fn ip_end_point(ai: &libc::addrinfo) -> Option<SocketAddr> {
560-    |                            ^^^^^^^^ not found in `libc`
561-
562:error[E0531]: cannot find unit struct, unit variant or constant `AF_INET` in crate `libc`
563-   --> net\src\host_resolver_system_task.rs:123:15
564-    |
565-123 |         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr_in>() => {
566-    |               ^^^^^^^ not found in `libc`
567-
568:error[E0425]: cannot find type `sockaddr_in` in crate `libc`
569-   --> net\src\host_resolver_system_task.rs:123:59
570-    |
571-123 |         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr_in>() => {
572-    |                                                           ^^^^^^^^^^^
573-    |
574-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
575-    |
576-200 |         $pub struct $i { $($field)* }
577-    |         -------------- similarly named struct `sockaddr` defined here
578-    |
579-help: a struct with a similar name exists
580-    |
581-123 -         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr_in>() => {
582-123 +         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr>() => {
583-    |
584-
585:error[E0425]: cannot find type `sockaddr_in` in crate `libc`
586-   --> net\src\host_resolver_system_task.rs:125:60
587-    |
588-125 |             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in) };
589-    |                                                            ^^^^^^^^^^^
590-    |
591-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
592-    |
593-200 |         $pub struct $i { $($field)* }
594-    |         -------------- similarly named struct `sockaddr` defined here
595-    |
596-help: a struct with a similar name exists
597-    |
598-125 -             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in) };
599-125 +             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr) };
600-    |
601-
602:error[E0531]: cannot find unit struct, unit variant or constant `AF_INET6` in crate `libc`
603-   --> net\src\host_resolver_system_task.rs:129:15
604-    |
605-129 |         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr_in6>() => {
606-    |               ^^^^^^^^ not found in `libc`
607-
608:error[E0425]: cannot find type `sockaddr_in6` in crate `libc`
609-   --> net\src\host_resolver_system_task.rs:129:60
610-    |
611-129 |         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr_in6>() => {
612-    |                                                            ^^^^^^^^^^^^
613-    |
614-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
615-    |
616-200 |         $pub struct $i { $($field)* }
617-    |         -------------- similarly named struct `sockaddr` defined here
618-    |
619-help: a struct with a similar name exists
620-    |
621-129 -         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr_in6>() => {
622-129 +         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr>() => {
623-    |
624-
625:error[E0425]: cannot find type `sockaddr_in6` in crate `libc`
626-   --> net\src\host_resolver_system_task.rs:131:60
627-    |
628-131 |             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in6) };
629-    |                                                            ^^^^^^^^^^^^
630-    |
631-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
632-    |
633-200 |         $pub struct $i { $($field)* }
634-    |         -------------- similarly named struct `sockaddr` defined here
635-    |
636-help: a struct with a similar name exists
637-    |
638-131 -             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in6) };
639-131 +             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr) };
640-    |
641-
642:error[E0425]: cannot find type `addrinfo` in crate `libc`
643-   --> net\src\host_resolver_system_task.rs:148:26
644-    |
645-148 |     let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
646-    |                          ^^^^^^^^ not found in `libc`
647-
648:error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
649-   --> net\src\host_resolver_system_task.rs:150:45
650-    |
651-150 |         AddressFamily::Unspecified => libc::AF_UNSPEC,
652-    |                                             ^^^^^^^^^ not found in `libc`
653-
654:error[E0425]: cannot find value `AF_INET` in crate `libc`
655-   --> net\src\host_resolver_system_task.rs:151:38
656-    |
657-151 |         AddressFamily::Ipv4 => libc::AF_INET,
658-    |                                      ^^^^^^^ not found in `libc`
659-
660:error[E0425]: cannot find value `AF_INET6` in crate `libc`
661-   --> net\src\host_resolver_system_task.rs:152:38
662-    |
663-152 |         AddressFamily::Ipv6 => libc::AF_INET6,
664-    |                                      ^^^^^^^^ not found in `libc`
665-
666:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
667-   --> net\src\host_resolver_system_task.rs:154:28
668-    |
669-154 |     hints.ai_flags = libc::AI_ADDRCONFIG;
670-    |                            ^^^^^^^^^^^^^ not found in `libc`
671-
672:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
673-   --> net\src\host_resolver_system_task.rs:156:34
674-    |
675-156 |         hints.ai_flags &= !libc::AI_ADDRCONFIG;
676-    |                                  ^^^^^^^^^^^^^ not found in `libc`
677-
678:error[E0425]: cannot find value `AI_CANONNAME` in crate `libc`
679-   --> net\src\host_resolver_system_task.rs:159:33
680-    |
681-159 |         hints.ai_flags |= libc::AI_CANONNAME;
682-    |                                 ^^^^^^^^^^^^ not found in `libc`
683-
684:error[E0425]: cannot find value `SOCK_STREAM` in crate `libc`
685-   --> net\src\host_resolver_system_task.rs:162:31
686-    |
687-162 |     hints.ai_socktype = libc::SOCK_STREAM;
688-    |                               ^^^^^^^^^^^ not found in `libc`
689-
690:error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
691-   --> net\src\host_resolver_system_task.rs:166:34
692-    |
693-166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
694-    |                                  ^^^^^^^^^ not found in `libc`
695-
696:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
697-   --> net\src\host_resolver_system_task.rs:166:70
698-    |
699-166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
700-    |                                                                      ^^^^^^^^^^^^^ not found in `libc`
701-
702:error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
703-   --> net\src\host_resolver_system_task.rs:174:37
704-    |
705-174 |             hints.ai_family = libc::AF_UNSPEC;
706-    |                                     ^^^^^^^^^ not found in `libc`
707-
708:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
709-   --> net\src\host_resolver_system_task.rs:177:35
710-    |
711-177 |         if hints.ai_flags & libc::AI_ADDRCONFIG != 0 {
712-    |                                   ^^^^^^^^^^^^^ not found in `libc`
713-
714:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
715-   --> net\src\host_resolver_system_task.rs:178:38
716-    |
717-178 |             hints.ai_flags &= !libc::AI_ADDRCONFIG;
718-    |                                      ^^^^^^^^^^^^^ not found in `libc`
719-
720:error[E0599]: no method named `as_bytes` found for struct `OsString` in the current scope
721-  --> net\src\dns_config_service_linux.rs:67:33
722-   |
723-67 |         .map(|(_, value)| value.as_bytes().to_vec())
724-   |                                 ^^^^^^^^
725-   |
726-help: there is a method `as_encoded_bytes` with a similar name
727-   |
728-67 |         .map(|(_, value)| value.as_encoded_bytes().to_vec())
729-   |                                    ++++++++
730-
731-Some errors have detailed explanations: E0425, E0432, E0433, E0531, E0599.
732-For more information about an error, try `rustc --explain E0425`.
733:error: could not compile `apiclient-net` (lib) due to 41 previous errors
734-warning: build failed, waiting for other jobs to finish...
735-warning: `apiclient-net-stack` (lib) generated 2 warnings (run `cargo fix --lib -p apiclient-net-stack` to apply 2 suggestions)
```

## no probe feature
command: bash -c t="$(cargo tree --locked -e features -p apiclient-host -p apiclient-net-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 1
```
```

## copy
command: cp target/release/apiclient-host.exe target/release/apiclient-net-process.exe D:\a\_temp/built/
exit: 1
seconds: 0
```
cp: cannot stat 'target/release/apiclient-host.exe': No such file or directory
cp: cannot stat 'target/release/apiclient-net-process.exe': No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-host.exe apiclient-host 0b7aa2e96f01c736ac20df9773ab9ce3041b0c2d959e16012659152f44a10b7e
exit: 1
seconds: 0
```
-: line 1: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-net-process.exe apiclient-net-process 0b7aa2e96f01c736ac20df9773ab9ce3041b0c2d959e16012659152f44a10b7e
exit: 1
seconds: 1
```
-: line 1: D:\a\_temp/built/apiclient-net-process.exe: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## sandbox selftest
command: D:\a\_temp/built/apiclient-host.exe --sandbox-selftest --net-process D:\a\_temp/built/apiclient-net-process.exe
exit: 127
seconds: 0
```
../testing/ci/report.sh: line 24: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 5
