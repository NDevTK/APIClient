#!/bin/bash
# try.sh: what a build with the compiler's profile costs and gives, with the published apps as what it is taken from
set -x
R=$RUNNER_TEMP; mkdir -p $R/raw $R/res $R/apps $R/rec; T=$R/res/times.txt
P="-p apiclient-host -p apiclient-net-process -p apiclient-renderer-process"
took() { local n=$1 b=$(date +%s); shift; "$@"; local rc=$?; echo "$n: $(( $(date +%s) - b )) s, rc $rc" >> $T; return $rc; }
both() { cargo build --locked --release -p apiclient-renderer-process --example heard_renderer -p renderer-solver --example explore; }
nproc >> $T
took "programs, plain, from nothing" cargo build --locked --release $P || exit 1
took "examples, plain" both || exit 1
cp target/release/examples/heard_renderer $R/res/heard.plain; cp target/release/examples/explore $R/res/explore.plain
touch renderer/solver/src/lib.rs; took "programs, plain, the solver changed" cargo build --locked --release $P
A="${APPS:-open-webui directus airflow}"
rustup component add llvm-tools; PD=$(find $(rustc --print sysroot) -name 'llvm-profdata*' | head -1)
rm -rf $R/raw/*
CARGO_TARGET_DIR=$R/gen RUSTFLAGS="-Cprofile-generate=$R/raw" took "examples, counting, from nothing" both || exit 1
rm -rf $R/raw/*
# what it is taken from: some millions of the solver, and the visit again
train_solver() { node testing/apps.mjs --explore $R/gen/release/examples/explore --dir $R/apps --at ${M:-10} $A; }
took "apps in the solver, counted" train_solver
port=8100
for a in $A; do
  port=$((port + 1)); page=$(node -e "import('$PWD/testing/published_apps.mjs').then(({ APPS }) => console.log(APPS['$a'].page ?? '/'))")
  node testing/pgo/serve.mjs $R/apps/$a/site $port & s=$!
  sleep 1; took "$a heard" timeout 200 node testing/heard.mjs target/release $R/res/heard.plain $R/rec/$a http://127.0.0.1:$port$page
  kill $s; ls -la $R/rec
  took "$a again, counted" timeout 600 $R/gen/release/examples/heard_renderer --again $R/rec/$a > /dev/null
done
ls -la $R/raw; ls $R/raw | wc -l >> $T
$PD merge -o $R/res/p.profdata $R/raw/*.profraw || exit 1; ls -la $R/res/p.profdata >> $T
$PD show $R/res/p.profdata | tail -8 >> $T
export CARGO_TARGET_DIR=$R/use RUSTFLAGS="-Cprofile-use=$R/res/p.profdata"
took "programs, by the profile, from nothing" cargo build --locked --release $P || exit 1
took "examples, by the profile" both || exit 1
cp $R/use/release/examples/heard_renderer $R/res/heard.pgo; cp $R/use/release/examples/explore $R/res/explore.pgo
touch renderer/solver/src/lib.rs; took "programs, by the profile, the solver changed" cargo build --locked --release $P
ls -la $R/use/release/apiclient-* target/release/apiclient-* >> $T
# what it gives here, by turns
for i in 1 2 3 4 5; do for k in plain pgo; do for a in $A; do
  /usr/bin/time -f "$a visit $k %U user %S system %M KB" -a -o $T $R/res/heard.$k --again $R/rec/$a > /dev/null
done; done; done
cp -r $R/rec $R/res/rec
cat $T
