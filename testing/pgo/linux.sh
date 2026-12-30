#!/bin/bash
# linux.sh: takes the profile and says which functions it has
set -x
R=$RUNNER_TEMP; mkdir -p $R/raw $R/res/rec $R/apps; T=$R/res/times.txt
took() { local n=$1 b=$(date +%s); shift; "$@"; local rc=$?; echo "$n: $(( $(date +%s) - b )) s, rc $rc" >> $T; return $rc; }
rustc -O testing/pgo/same_names.rs -o $R/same_names || exit 1
export RUSTC_WRAPPER=$R/same_names
P="-p apiclient-host -p apiclient-net-process -p apiclient-renderer-process"
A="open-webui directus airflow"
rustup component add llvm-tools; PD=$(find $(rustc --print sysroot) -name 'llvm-profdata*' | head -1)
export CARGO_TARGET_DIR=$R/gen
RUSTFLAGS="-Cprofile-generate=$R/raw" took "counting: programs and examples in one" cargo build --locked --release $P --example heard_renderer -p renderer-solver --example explore --bins || exit 1
rm -rf $R/raw/*
took "apps in the solver, counted" node testing/apps.mjs --explore $R/gen/release/examples/explore --dir $R/apps --at 10 $A
port=8100
for a in $A; do
  port=$((port + 1)); page=$(node -e "import('$PWD/testing/published_apps.mjs').then(({ APPS }) => console.log(APPS['$a'].page ?? '/'))")
  node testing/pgo/serve.mjs $R/apps/$a/site $port & s=$!
  sleep 1; took "$a heard" timeout 200 node testing/heard.mjs $R/gen/release $R/gen/release/examples/heard_renderer $R/res/rec/$a http://localhost:$port$page
  kill $s
  took "$a again, counted" timeout 600 $R/gen/release/examples/heard_renderer --again $R/res/rec/$a > /dev/null
done
ls -la $R/res/rec >> $T; ls $R/raw | wc -l >> $T
$PD merge -o $R/res/p.profdata $R/raw/*.profraw || exit 1
$PD show --all-functions $R/res/p.profdata | grep '^  [^ ].*:$' > $R/res/functions.txt; wc -l $R/res/functions.txt >> $T
cat $T
