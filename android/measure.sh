#!/bin/bash
# What the head costs while nobody talks to it: pictures drawn once (auto), the
# GPU always (gpu), no head (off). The screen is on, DeskBot is in sight, nobody
# touches the phone. The same blinks and looks each time.
#   android/measure.sh [seconds for each, 15]
set -u
SEC=${1:-15}
adb shell "SEC=$SEC sh -s" <<'PHONE'
A=org.cheip.deskbot S=$A/.Brain
P=$(pidof $A) F=$(pidof surfaceflinger) C=$(pgrep -f 'composer' | head -1)
[ -n "$P" ] || { echo "DeskBot does not run"; exit 1; }
U=$(stat -c %u /proc/$P)
test_() { dumpsys activity service $S test "$@" >/dev/null; }
# hundredths of a second of CPU so far
cpu() { [ -n "$1" ] && sed 's/.*) //' /proc/$1/stat 2>/dev/null | { read -r l; set -- $l; echo $((${12:-0} + ${13:-0})); }; }
# microseconds of GPU so far, of one uid
gpu() { dumpsys gpu --gpuwork 2>/dev/null | awk -v u=$1 '$2 == u {n += $3} END {printf "%d", n / 1000}'; }
echo "way    CPU ms/s: app  surfaceflinger  composer | GPU ms/s: app  system | PSS MB | plays/changes/frames"
for w in off auto gpu; do
	test_ way $w; sleep 3; test_ life 1 7
	a=$(cpu $P) f=$(cpu $F) c=$(cpu $C) g=$(gpu $U) s=$(gpu 1000) t=$(date +%s%N)
	sleep $SEC
	a2=$(cpu $P) f2=$(cpu $F) c2=$(cpu $C) g2=$(gpu $U) s2=$(gpu 1000) t2=$(date +%s%N)
	n=$(dumpsys activity service $S | grep -oE "(frames|plays|changes) [0-9]+" | awk '{v[$1]=$2} END {print v["plays"] "/" v["changes"] "/" v["frames"]}')
	m=$(dumpsys meminfo $A | grep -oE "TOTAL PSS: +[0-9]+" | grep -oE "[0-9]+$")
	awk -v w=$w -v ms=$(((t2 - t) / 1000000)) -v a=$((a2 - a)) -v f=$((f2 - f)) -v c=$((${c2:-0} - ${c:-0})) -v g=$((g2 - g)) -v s=$((s2 - s)) -v m=${m:-0} -v n="$n" \
		'BEGIN {k = 1000 / ms; printf "%-5s %14.2f %15.2f %9.2f | %14.2f %7.2f | %6.1f | %s\n", w, a * 10 * k, f * 10 * k, c * 10 * k, g / 1000 * k, s / 1000 * k, m / 1024, n}'
done
test_ way auto
PHONE
