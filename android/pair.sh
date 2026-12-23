#!/bin/bash
# Lets the phone (over adb) use one of the user's machines.
#   android/pair.sh pc   "ADDRESS.."             this computer, only through pc/j2-pc-agent
#   android/pair.sh v50s "ADDRESS.." COMMAND..   a root shell; COMMAND runs what comes
#   android/pair.sh j2   "ADDRESS.." COMMAND..   after it over there, as "ssh j2" does
#   android/pair.sh                              only asks whether it reaches them
# ADDRESSES: the one at home first, then Tailscale's or a name (host[:port]).
# The phone's key is added there once, and nothing is taken away. The machine's
# own key and its addresses go to the phone; none of this is in the repository.
set -euo pipefail
S=org.cheip.deskbot/.Brain
phone() { adb shell "dumpsys activity service $S test $*" | tr -d '\r'; }
reach() { # (with a dark screen the system freezes DeskBot now and then: the first question may only wake it)
	for _ in 1 2 3; do phone reach | grep -oE "(pc|v50s|j2): .*" && return; sleep 1; done
	echo "the phone knows no machine, or DeskBot does not run" >&2; exit 1
}
[ $# = 0 ] && { reach; exit; }
ID=$1 AT=${2:?addresses?}; shift 2
[[ $AT =~ ^[A-Za-z0-9.:\ -]+$ ]] || { echo "odd addresses" >&2; exit 1; }
KEY=$(phone key | grep -oE "ssh-ed25519 [A-Za-z0-9+/=]+ [a-z0-9-]+") || { echo "no key: is this version of DeskBot running on the phone?" >&2; exit 1; }
HOSTKEY=/etc/ssh/ssh_host_ed25519_key.pub

case $ID in
pc)
	AGENT=$HOME/.local/bin/j2-pc-agent
	[ -x "$AGENT" ] || { echo "first: pc/install (no $AGENT)" >&2; exit 1; }
	F=$HOME/.ssh/authorized_keys LINE="restrict,command=\"$AGENT\" $KEY"
	install -d -m 700 "$HOME/.ssh"
	grep -qsF "${KEY% *}" "$F" || { [ -s "$F" ] && [ -n "$(tail -c1 "$F")" ] && echo >> "$F"; echo "$LINE" >> "$F"; chmod 600 "$F"; echo "added to $F"; }
	HOST=$(cut -d' ' -f2 $HOSTKEY) USER_=$(id -un)
	# the card that can wake it: a wired one
	for d in /sys/class/net/*; do
		[ -e "$d/device" ] && [ ! -e "$d/wireless" ] && [ "$(cat "$d/device/power/wakeup" 2>/dev/null)" = enabled ] && phone conf pc.mac "$(cat "$d/address")" >/dev/null && break
	done
	DEV=$(ip -o -4 route show default | awk '{print $5; exit}')
	B=$(ip -o -4 addr show dev "$DEV" | grep -oE "brd [0-9.]+" | cut -d' ' -f2)
	[ -n "$B" ] && phone conf pc.broadcast "$B" >/dev/null
	;;
v50s | j2)
	[ $# -gt 0 ] || { echo "how is it reached from here?" >&2; exit 1; }
	# (a file that does not end with a new line would swallow the key)
	"$@" "mkdir -p -m 700 ~/.ssh; f=~/.ssh/authorized_keys; if grep -qsF '${KEY% *}' \$f; then :; else [ -s \$f ] && [ -n \"\$(tail -c1 \$f)\" ] && echo >> \$f; echo '$KEY' >> \$f; chmod 600 \$f; echo \"added to \$f\"; fi"
	HOST=$("$@" "cat $HOSTKEY" | cut -d' ' -f2) USER_=root
	;;
*) echo "pc, v50s or j2" >&2; exit 1 ;;
esac
[[ $HOST == AAAA* ]] || { echo "no host key" >&2; exit 1; }
phone conf "$ID.at" "$AT" >/dev/null
phone conf "$ID.host" "$HOST" >/dev/null
phone conf "$ID.user" "$USER_" >/dev/null
reach
