#!/bin/bash
# On an emulator (never on a phone in use: it presses keys): does the head
# start, stay, look right (try.sh look), can it be touched and carried, and does
# everything else on the screen still work (try.sh hands)? Two parts, so that
# they can run at the same time. Pictures and logs go to android/out/try.
set -u
cd "$(dirname "$0")"
PART=${1:-look}
A=org.cheip.deskbot S=$A/.Brain O=out/try BAD=0
mkdir -p $O
adb shell getprop ro.boot.qemu | grep -q 1 || { echo "not an emulator"; exit 2; }
state() { adb shell dumpsys activity service $S | grep -E "island|way "; }
pic() { adb exec-out screencap -p > "$O/$1.png"; }
say() { adb shell "dumpsys activity service $S $*" >/dev/null; }
is() { if [ "$2" = 1 ]; then echo "ok    $1"; else echo "FAIL  $1"; sed 's/^/        /' $O/state.txt; BAD=1; fi; }
check() { # name, what the state must contain
	state > $O/state.txt
	grep -qE "$2" $O/state.txt && is "$1" 1 || is "$1" 0
}
wait_for() { for _ in $(seq "${2:-20}"); do state | grep -qE "$1" && return; sleep 0.4; done; }
top() { adb shell dumpsys activity activities | grep -oE "topResumedActivity=.*" | head -1; }
IFS=x read -r W H < <(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1)
X=$((W - 12)) Y=$((H * 58 / 100))

adb logcat -c; adb logcat -v time > $O/log.txt & LOG=$!
adb install -r -g out/DeskBot.apk || exit 1
adb shell cmd role add-role-holder android.app.role.ASSISTANT $A
sleep 3
adb shell appops set $A SYSTEM_ALERT_WINDOW ignore; sleep 1
[ $PART = look ] && check "waits for the permission" "no island"
adb shell appops set $A SYSTEM_ALERT_WINDOW allow
wait_for "book [0-9]" 60
adb shell input keyevent HOME; sleep 2
check "there as soon as it is allowed" "island: ${W}x$H.*attached"
wait_for "pictures On" 40
check "its pictures are made" "gpu false, view false, pictures On, book [0-9]+x"
check "the pad is the black" "shown black"

if [ $PART = look ]; then
pic 1-rest
say face LISTENING; wait_for "view true"; sleep 1.5; say face @LVL 70; sleep 0.4; pic 2-listen
check "the GPU draws when awake" "gpu true, view true, pictures Off"
check "the pad grew and is clear" "shown clear"
say face "@TXT Mở nhạc trên máy tính đi"; say face "DANG NGHI"; sleep 1.5; pic 3-think
check "what was heard is there" "mood Think.*words true"
say face @EMO beaming; say face SPEAKING
say face "@TXT Xong rồi nè, nhạc đang chạy trên máy tính. Muốn đổi bài thì cứ nói t nghe, hoặc chạm vào mặt t một cái là t dừng lại ngay."
sleep 1; say face @LVL 60; sleep 0.4; pic 4-speak
check "it speaks with words" "mood Speak, feeling beaming.*words true"
adb shell dumpsys input > $O/input.txt
# (the large window's frame is empty and in the corner, or all under it is moved)
grep -qE "name=[^,]* DeskBot, .*frame=\[0,0\]\[0,0\]" $O/input.txt && is "the layers are where they belong" 1 || is "the layers are where they belong" 0
grep -E "name=.*DeskBot" $O/input.txt | grep -oE "name='[^']*'|frame=\[[^ ]*|touchableRegion=[^ ]*|inputConfig=[^,]*|alpha=[^,]*" | paste -sd' ' | cut -c1-500
say face READY; wait_for "view false"; sleep 0.5; pic 5-rest-again
check "pictures again after a talk" "view false, pictures On.*words false"
adb shell dumpsys SurfaceFlinger --list | grep -E "DeskBot|eye |words" > $O/layers.txt
grep -qE "DeskBot live|words" $O/layers.txt && { is "the live layers are gone" 0; cat $O/layers.txt; } || is "the live layers are gone" 1
sleep 10; check "the GPU is let go" "gpu false"
F() { grep -oE "frames [0-9]+" $O/state.txt; }
F1=$(F); sleep 6; state > $O/state.txt; [ "$F1" = "$(F)" ] && is "no frame drawn at rest" 1 || is "no frame drawn at rest ($F1, $(F))" 0
adb shell input keyevent SLEEP; sleep 2; adb shell input keyevent WAKEUP; sleep 1; pic 12-lock
adb shell wm dismiss-keyguard; sleep 2
check "there after the lock screen" "island: [0-9].*shown black"
say face LISTENING; wait_for "view true"; check "and awake" "mood Listen.*view true"
say face READY; wait_for "view false"
adb shell appops set $A SYSTEM_ALERT_WINDOW ignore; sleep 1.5; check "goes when it is forbidden" "no island"
adb shell appops set $A SYSTEM_ALERT_WINDOW allow; wait_for "pictures On" 40; check "and comes back" "pictures On"
adb shell dumpsys meminfo $A | grep -E "TOTAL PSS|Graphics:|Native Heap:|Java Heap:" | sed 's/^ */        /'

else
# the finger
adb shell screenrecord --bit-rate 8000000 --time-limit 25 /sdcard/try.mp4 & REC=$!
sleep 1
adb shell input tap $X $Y; wait_for "mood Listen"; pic 6-tapped
check "a tap wakes it" "mood (Listen|Think|Speak)"
wait_for "mood Speak" 40; sleep 1; pic 6b-speaks
adb shell input tap $((W - 150)) $Y; wait_for "mood Idle"; check "a tap ends it" "mood Idle"
sleep 1.5
adb shell input swipe $X $Y $((W / 4)) $((H / 4)) 700; sleep 1.5
check "carried to the other side" "mood Idle.*at the left"; pic 7-left
Y2=$(state | sed -nE 's/.*at the left ([0-9]+) of ([0-9]+).*/\1 \2/p' | awk -v h="$H" '{print int(h * $1 / $2)}')
adb shell input motionevent DOWN 12 "$Y2"
for k in $(seq 1 12); do adb shell input motionevent MOVE $((12 + k * W / 22)) $((Y2 + k * 20)); done
pic 8-carried; check "under the finger" "view true"
adb shell input motionevent UP $((12 + 12 * W / 22)) $((Y2 + 240)); sleep 1.5
check "and back to the right" "at the right"
adb shell input swipe $((W - 12)) $((Y2 + 240)) $((W - 200)) $((Y2 + 300)) 40; sleep 1.5
check "thrown" "mood Idle"
wait $REC; adb pull /sdcard/try.mp4 $O/ >/dev/null
adb shell input keyevent ASSIST; wait_for "mood Listen"
check "the phone's own way to call it" "mood (Listen|Think|Speak)"
say face READY; wait_for "pictures On"

# everything else
Y3=$(state | sed -nE 's/.*at the (left|right) ([0-9]+) of ([0-9]+).*/\2 \3/p' | awk -v h="$H" '{print int(h * $1 / $2)}')
for k in BACK HOME APP_SWITCH HOME; do adb shell input keyevent $k; sleep 0.7; done
check "stays through the keys" "island: [0-9].*shown black"
adb shell cmd statusbar expand-notifications; sleep 1; pic 9-shade
adb shell cmd statusbar collapse; sleep 1
adb shell am start -W -a android.settings.SETTINGS >/dev/null; sleep 1.5
T1=$(top); adb shell input tap $((W / 3)) $((H / 2)); sleep 2; T2=$(top); pic 10-app
[ -n "$T1" ] && [ "$T1" != "$T2" ] && is "the app under it is touched" 1 || is "the app under it is touched ($T1, $T2)" 0
grep -q "Untrusted touch" $O/log.txt && is "no touch is held back" 0 || is "no touch is held back" 1
check "and it is not" "mood Idle"
adb shell cmd window user-rotation lock 1; sleep 3; pic 11-wide
adb shell dumpsys window displays | grep -oE "cur=[0-9]+x[0-9]+" | head -1
check "away on its side" "hidden"
adb shell cmd window user-rotation lock 0; wait_for "pictures On"; sleep 1; pic 11b-upright
check "back upright" "shown black"
fi
state | sed 's/^ */        /'
kill $LOG 2>/dev/null
grep -E " (DeskBot|AndroidRuntime) *\(|panic:" $O/log.txt | grep -vE "AndroidRuntime.*(START|Using default|Calling main|Shutting down|D/|I/)" | cut -c1-220 | tail -40
grep -q "Process: $A" $O/log.txt && is "it did not crash" 0 || is "it did not crash" 1
[ $BAD = 0 ] && echo "all fine" || echo "NOT fine"
exit $BAD
