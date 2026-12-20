#!/bin/sh
# usage: run_case.sh <probe> <file|missing|read_failed> <resolv.conf> <hostname> [NAME=value...]
# Runs the probe in fresh network, mount and UTS namespaces (root): the input is bound over /etc/resolv.conf
# (or /etc is emptied, or the path is a directory), the host name is set, LOCALDOMAIN and RES_OPTIONS are
# unset unless given, and the only interface is lo, index 1.
probe="$1" mode="$2" conf="$3" host="$4"; shift 4
exec unshare -n -m -u --propagation private sh -c '
probe=$1 mode=$2 conf=$3 host=$4; shift 4
case $mode in
  file) mount --bind "$conf" /etc/resolv.conf || exit 9 ;;
  missing) mount -t tmpfs none /etc || exit 9 ;;
  read_failed) { mount -t tmpfs none /etc && mkdir /etc/resolv.conf; } || exit 9 ;;
  *) exit 9 ;;
esac
printf %s "$host" > /proc/sys/kernel/hostname || exit 9
exec env -u RES_OPTIONS -u LOCALDOMAIN "$@" "$probe"
' sh "$probe" "$mode" "$conf" "$host" "$@"
