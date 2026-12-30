#!/bin/bash
# windows.sh <directory of the profile>: whether the profile of Linux says anything of this system's build
set -x
R=$RUNNER_TEMP; G=$1; mkdir -p $R/res; T=$R/res/windows.txt
took() { local n=$1 b=$(date +%s); shift; "$@"; local rc=$?; echo "$n: $(( $(date +%s) - b )) s, rc $rc" >> $T; return $rc; }
rustc -O testing/pgo/same_names.rs -o $R/same_names.exe || exit 1
E="-p apiclient-renderer-process --example heard_renderer -p renderer-solver --example explore"
P=$(cygpath -w $G/p.profdata 2>/dev/null || echo $G/p.profdata); X=$([ -n "$WINDIR" ] && echo .exe)
CARGO_TARGET_DIR=$R/plain took "plain" cargo build --locked --release $E || exit 1
CARGO_TARGET_DIR=$R/use RUSTC_WRAPPER=$R/same_names$X RUSTFLAGS="-Cprofile-use=$P -Cllvm-args=-pgo-warn-missing-function" took "by the profile" cargo build --locked --release $E 2> $R/res/said.txt || { tail -50 $R/res/said.txt; exit 1; }
grep -c "no profile data available" $R/res/said.txt >> $T; grep -c "hash mismatch\|control flow change" $R/res/said.txt >> $T
grep "no profile data available" $R/res/said.txt | sed 's/.*function //' | head -3000 > $R/res/missing.txt
cp $R/plain/release/examples/heard_renderer$X $R/res/heard.plain$X; cp $R/use/release/examples/heard_renderer$X $R/res/heard.pgo$X
cat > $R/time.py <<'P'
import subprocess, sys, ctypes, time
def spent(args):
    p = subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); p.wait()
    if sys.platform != 'win32': return 0
    of = [ctypes.c_ulonglong() for _ in range(4)]
    ctypes.windll.kernel32.GetProcessTimes(int(p._handle), *[ctypes.byref(x) for x in of])
    return of[3].value / 1e7
for turn in range(7):
    for app in ('open-webui', 'directus', 'airflow'):
        for of in ('plain', 'pgo'):
            print(app, of, round(spent([sys.argv[1] + '/heard.' + of + sys.argv[3], '--again', sys.argv[2] + '/rec/' + app]), 3))
P
python $R/time.py $R/res "$G" "$X" | sort >> $T
cat $T
