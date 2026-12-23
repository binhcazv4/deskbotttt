#!/bin/bash
# On an emulator (never on a phone in use: it presses keys): does the island
# start, stay, look right? Pictures and logs go to android/out/try.
set -u
cd "$(dirname "$0")"
A=org.cheip.deskbot S=$A/.Brain O=out/try BAD=0
mkdir -p $O
adb shell getprop ro.boot.qemu | grep -q 1 || { echo "not an emulator"; exit 2; }
state() { adb shell dumpsys activity service $S | grep -E "island|way "; }
pic() { adb exec-out screencap -p > "$O/$1.png"; }
say() { adb shell "dumpsys activity service $S $*" >/dev/null; }
check() { # name, what the state must contain
	state > $O/state.txt
	if grep -qE "$2" $O/state.txt; then echo "ok    $1"; else echo "FAIL  $1"; sed 's/^/        /' $O/state.txt; BAD=1; fi
}
wait_for() { for _ in $(seq 15); do state | grep -qE "$1" && return; sleep 0.5; done; }
W=$(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1); X=$((${W%x*} / 2)) Y=$((${W%x*} * 23 / 360))

adb logcat -c; adb logcat -v time > $O/log.txt & LOG=$!
adb install -r -g out/DeskBot.apk || exit 1
adb shell cmd role add-role-holder android.app.role.ASSISTANT $A
for _ in $(seq 20); do state | grep -q "book [0-9]" && break; sleep 1; done
adb shell input keyevent HOME; sleep 2
check "there after the start" "taken.*attached"
check "its pictures are made" "gpu false, view false, pictures On, book [0-9]+x"
check "the pad is the black" "shown black"
pic 1-rest
say face LISTENING; wait_for "view true"; sleep 1.5; say face @LVL 70; sleep 0.4; pic 2-listen
check "the GPU draws when awake" "gpu true, view true, pictures Off"
check "the pad grew and is clear" "shown clear"
say face "DANG NGHI"; sleep 1.5; pic 3-think
say face SPEAKING; say face @EMO happy; sleep 1.5; say face @LVL 60; sleep 0.4; pic 4-speak
adb shell dumpsys input > $O/input.txt
grep -E "name=.*DeskBot" $O/input.txt | grep -oE "name='[^']*'|frame=\[[^ ]*|touchableRegion=[^ ]*|inputConfig=[^,]*" | paste -sd' ' | cut -c1-400
say face READY; wait_for "view false"; sleep 0.5; pic 5-rest-again
check "pictures again after a talk" "view false, pictures On"
adb shell dumpsys SurfaceFlinger --list | grep -E "DeskBot|island|eye " > $O/layers.txt
grep -q "DeskBot live" $O/layers.txt && { echo "FAIL  the live layer is left on the screen"; BAD=1; } || echo "ok    the live layer is gone"
sleep 10; check "the GPU is let go" "gpu false"
F() { grep -oE "frames [0-9]+" $O/state.txt; }
F1=$(F); sleep 6; state > $O/state.txt; [ "$F1" = "$(F)" ] && echo "ok    no frame drawn at rest" || { echo "FAIL  draws at rest: $F1 $(F)"; BAD=1; }
adb shell input tap $X $Y; wait_for "mood Listen"; sleep 1; pic 6-tapped
check "a tap wakes it" "mood Listen"
sleep 10; check "and it rests again" "mood Idle"
for k in BACK HOME APP_SWITCH HOME; do adb shell input keyevent $k; sleep 0.7; done
check "stays through the keys" "width [1-9].*shown black"
adb shell cmd statusbar expand-notifications; sleep 1; pic 7-shade
adb shell cmd statusbar collapse; sleep 1
adb shell input keyevent SLEEP; sleep 1.5; adb shell input keyevent WAKEUP; sleep 2; pic 8-lock
check "there after the screen was off" "width [1-9].*shown black"
adb shell input tap 60 $((Y + 900)); sleep 0.5; check "other touches are not taken" "mood Idle"
adb shell settings put system accelerometer_rotation 0; adb shell settings put system user_rotation 1; sleep 3; pic 9-wide
check "away on its side" "hidden"
adb shell settings put system user_rotation 0; sleep 4; pic 9b-upright
check "back upright" "shown black"
adb shell wm dismiss-keyguard; sleep 1
adb shell dumpsys meminfo $A | grep -E "TOTAL PSS|Graphics:|Native Heap:|Java Heap:" | sed 's/^ */        /'
state | sed 's/^ */        /'
kill $LOG 2>/dev/null
grep -E " (DeskBot|AndroidRuntime) *\(|panic:" $O/log.txt | grep -vE "AndroidRuntime.*(START|Using default|Calling main|Shutting down|D/|I/)" | cut -c1-220 | tail -40
grep -q "Process: $A" $O/log.txt && { echo "FAIL  it crashed"; BAD=1; }
[ $BAD = 0 ] && echo "all fine" || echo "NOT fine"
exit $BAD
