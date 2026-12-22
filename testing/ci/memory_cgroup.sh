# Sourced by a step that runs engines: puts the step's shell, and so every process it starts, in one memory cgroup
# that leaves the runner's own processes 2 GiB. A runner has no cgroup limit of its own, and an engine without a
# limit to read (engine/host/solver/ram_limit.h) grows until the machine is lost with the step's results.
ci_cg=/sys/fs/cgroup/ci-engines
ci_max=$(( ($(awk '/^MemTotal:/ { print $2 }' /proc/meminfo) - 2 * 1024 * 1024) * 1024 ))
echo +memory | sudo tee /sys/fs/cgroup/cgroup.subtree_control > /dev/null
sudo mkdir "$ci_cg"
echo "$ci_max" | sudo tee "$ci_cg/memory.max" > /dev/null
echo 0 | sudo tee "$ci_cg/memory.swap.max" > /dev/null
echo $$ | sudo tee "$ci_cg/cgroup.procs" > /dev/null
[ "$(cat /proc/self/cgroup)" = "0::/ci-engines" ] || { echo "the step is not in $ci_cg: $(cat /proc/self/cgroup)" >&2; exit 1; }
# Each process also has a quarter of it for itself (RLIMIT_DATA, which the engine reads too): the steps run three or four
# engines at a time, and without this one that grows takes the memory its neighbours then fail for.
ulimit -S -d $((ci_max / 4 / 1024))
echo "memory limit of this step: $((ci_max / 1024 / 1024)) MiB"
