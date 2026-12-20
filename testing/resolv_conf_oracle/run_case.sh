#!/bin/sh
# usage: run_case.sh <probe> <mode> <resolv.conf> <hostname> [NAME=value...]
# Runs the probe in fresh network, mount and UTS namespaces (root): the input is bound over /etc/resolv.conf
# (mode file), or /etc is emptied and the path is absent (missing), a directory (read_failed), a dangling link
# (dangling_link), a link to itself (link_loop), a path through a file (through_file), or a file the probe,
# run as nobody, may not read (no_permission). The host name is set, LOCALDOMAIN and RES_OPTIONS are unset
# unless given, and the only interface is lo, index 1.
probe="$1" mode="$2" conf="$3" host="$4"; shift 4
exec unshare -n -m -u --propagation private sh -c '
probe=$1 mode=$2 conf=$3 host=$4; shift 4
as=
case $mode in
  file) mount --bind "$conf" /etc/resolv.conf || exit 9 ;;
  *) mount -t tmpfs none /etc && chmod 755 /etc || exit 9 ;;
esac
case $mode in
  file|missing) ;;
  read_failed) mkdir /etc/resolv.conf || exit 9 ;;
  dangling_link) ln -s /nonexistent /etc/resolv.conf || exit 9 ;;
  link_loop) ln -s resolv.conf /etc/resolv.conf || exit 9 ;;
  through_file) { touch /etc/file && ln -s /etc/file/resolv.conf /etc/resolv.conf; } || exit 9 ;;
  no_permission)
    { printf "nameserver 9.9.9.9\n" > /etc/resolv.conf && chmod 000 /etc/resolv.conf &&
      cp "$probe" /etc/probe && chmod 755 /etc/probe; } || exit 9
    probe=/etc/probe as="setpriv --reuid=65534 --regid=65534 --clear-groups" ;;
  *) exit 9 ;;
esac
printf %s "$host" > /proc/sys/kernel/hostname || exit 9
exec $as env -u RES_OPTIONS -u LOCALDOMAIN "$@" "$probe"
' sh "$probe" "$mode" "$conf" "$host" "$@"
