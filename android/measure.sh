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
# microseconds of CPU so far, of all its threads
cpu() { [ -n "$1" ] && cat /proc/$1/task/*/schedstat 2>/dev/null | awk '{n += $1} END {printf "%.0f", n / 1000}'; }
# microseconds of GPU so far, of one uid
gpu() { dumpsys gpu --gpuwork 2>/dev/null | awk -v u=$1 '$2 == u {n += $3} END {printf "%.0f", n / 1000}'; }
echo "way    CPU ms/s: app  surfaceflinger  composer | GPU ms/s: app  system | PSS MB | plays/changes/frames"
for w in off auto gpu; do
	test_ way $w; sleep 3; test_ life 1 7
	from="$(cpu $P) $(cpu $F) $(cpu $C) $(gpu $U) $(gpu 1000) $(date +%s%N)"
	sleep $SEC
	to="$(cpu $P) $(cpu $F) $(cpu $C) $(gpu $U) $(gpu 1000) $(date +%s%N)"
	n=$(dumpsys activity service $S | grep -oE "(frames|plays|changes) [0-9]+" | awk '{v[$1]=$2} END {print v["plays"] "/" v["changes"] "/" v["frames"]}')
	m=$(dumpsys meminfo $A | grep -oE "TOTAL PSS: +[0-9]+" | grep -oE "[0-9]+$")
	# (the shell over there counts with 32 bits only)
	echo "$from $to $w ${m:-0} $n" | awk '{k = 1e6 / ($12 - $6)
		printf "%-5s %14.2f %15.2f %9.2f | %14.2f %7.2f | %6.1f | %s\n", $13, ($7 - $1) * k, ($8 - $2) * k, ($9 - $3) * k, ($10 - $4) * k, ($11 - $5) * k, $14 / 1024, $15}'
done
test_ way auto
PHONE
