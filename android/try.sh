#!/bin/bash
# On an emulator (never on a phone in use: it presses keys): does the head
# start, stay, look right (try.sh look), can it be touched and carried, and does
# everything else on the screen still work (try.sh hands), does it hear and talk
# (try.sh talk, with a pretend server: a build for the emulator knows no other), does it ask before it
# does something on a machine (try.sh cards, this computer plays all of them), does
# it look through the camera and at what another app shares (try.sh eyes), does it do
# what it was once asked for and could not (try.sh helps)?
# Six parts, so that they can run at the same time. Pictures and logs go to
# android/out/try.
set -u
cd "$(dirname "$0")"
PART=${1:-look}
A=org.cheip.deskbot S=$A/.Brain O=out/try BAD=0
mkdir -p $O
adb shell getprop ro.boot.qemu | grep -q 1 || { echo "not an emulator"; exit 2; }
state() { adb shell dumpsys activity service $S | grep -E "island|way |card"; }
pic() { adb exec-out screencap -p > "$O/$1.png"; }
say() { adb shell "dumpsys activity service $S $*" >/dev/null; }
conf() { # a setting, and whether it was taken
	for _ in $(seq 8); do adb shell "dumpsys activity service $S test conf $*" | grep -qE "^ *ok" && return; sleep 1; done
	echo "FAIL  the setting $1"; exit 1
}
is() { if [ "$2" = 1 ]; then echo "ok    $1"; else echo "FAIL  $1"; sed 's/^/        /' $O/state.txt; BAD=1; fi; }
check() { # name, what the state must contain
	state > $O/state.txt
	grep -qE "$2" $O/state.txt && is "$1" 1 || is "$1" 0
}
soon() { # the same, as soon as it does (it may be over a moment later)
	for _ in $(seq "${3:-60}"); do state > $O/state.txt; grep -qP "$2" $O/state.txt && { is "$1" 1; return; }; sleep 0.3; done
	is "$1" 0
}
wait_for() { for _ in $(seq "${2:-20}"); do state | grep -qE "$1" && return; sleep 0.4; done; }
settled() { # the window for the finger is where the head wants it (the emulator is slow)
	local p f
	for _ in $(seq 25); do
		p=$(state | grep -oE "pad \[[-0-9,]+\]\[[-0-9,]+\]" | cut -c5-)
		f=$(adb shell dumpsys input | grep -E "name=[^,]*DeskBot pad" | head -1)
		[[ -n $p && $f == *" frame=$p,"* && $f == *"touchableRegion=$p,"* ]] && return
		sleep 0.3
	done
	echo "        (the pad is not where it should be: $p)"
}
corners() { grep -oE "[-0-9]+,[-0-9]+\]\[[-0-9]+,[-0-9]+" | head -1 | grep -oE "[-0-9]+" | paste -sd' '; }
fits() { # the live layer is as small as the head: Android gives other apps no touches under it
	local l t r b pl pt pr pb
	for _ in $(seq 25); do
		adb shell dumpsys input > $O/input.txt
		read -r l t r b < <(grep -E "name=[^,]*DeskBot live" $O/input.txt | grep -oE " frame=[^ ]+" | corners)
		read -r pl pt pr pb < <(state | grep -oE "pad [^ ]+" | corners)
		[ -n "${b:-}" ] && [ -n "${pb:-}" ] && [ $((pl - l)) -le 40 ] && [ $((pt - t)) -le 40 ] && [ $((r - pr)) -le 40 ] && [ $((b - pb)) -le 40 ] && { is "$1" 1; return; }
		sleep 0.3
	done
	echo "        (live: ${l:-} ${t:-} ${r:-} ${b:-}, pad: ${pl:-} ${pt:-} ${pr:-} ${pb:-})"; is "$1" 0
}
one_network() { # the one that stays: the emulator's Wi-Fi goes away now and then, for half a minute
	local n
	adb shell svc wifi disable
	for _ in $(seq 120); do
		adb shell dumpsys connectivity > $O/net.txt
		n=$(grep -m1 "Active default network: [0-9]" $O/net.txt | grep -oE "[0-9]+" | tail -1)
		[ -n "$n" ] && grep -qE "NetworkAgentInfo\{network\{$n\} .*ni\{MOBILE.* CONNECTED" $O/net.txt && { sleep 2; return; }
		sleep 0.5
	done
	echo "        (no network)"
}
top() { adb shell dumpsys activity activities | grep -oE "topResumedActivity=.*" | head -1; }
# the cards (Card.java)
tool() { N=$(grep -ac "DeskBot.*tool: " $O/log.txt); adb shell "dumpsys activity service $S test tool $1 '$2'" > $O/tool.txt; }
card() { adb shell dumpsys activity service $S | grep card | tee $O/state.txt; }
wait_card() { for _ in $(seq "${2:-60}"); do card | grep -qE "$1" && break; sleep 0.3; done; sleep 0.7; card | grep -qE "$1"; }
asks() { wait_card "$2" && is "$1" 1 || is "$1" 0; }
press() { # what stands on it, how long
	local p w; p=$(card | grep -oE "\[$1\] -?[0-9]+ -?[0-9]+" | head -1 | grep -oE "[0-9]+ [0-9]+$")
	# (where the window is: over a keyboard it is moved without being told)
	adb shell dumpsys window windows > $O/windows.txt
	w=$(awk '/Window #.*DeskBot card}/ {on = 1} on && match($0, / frame=\[[0-9]+,[0-9]+/) {print substr($0, RSTART + 8, RLENGTH - 8); exit}' $O/windows.txt | tr , ' ')
	read -r px py wx wy <<<"$p $w"
	[ -n "$wy" ] || { is "there is a button $1" 0; return; }
	p="$((px + wx)) $((py + wy))"
	if [ -n "${2:-}" ]; then adb shell input swipe $p $p "$2"; else adb shell input tap $p; fi
}
keys() { # the keyboard comes by itself
	for _ in $(seq 25); do
		adb shell dumpsys window windows > $O/windows.txt
		awk '/Window #/ {on = /InputMethod}/} on && /isVisible=true/ {f = 1} END {exit !f}' $O/windows.txt && { is "$1" 1; sleep 0.7; return; }
		sleep 0.3
	done
	is "$1" 0
}
N=0
says() { # name, what the tool answers
	local n
	# (what takes no time is answered at once, the rest is in the log)
	if grep -q '"isError"' $O/tool.txt; then cp $O/tool.txt $O/state.txt; else
		for _ in $(seq 80); do n=$(grep -ac "DeskBot.*tool: " $O/log.txt); [ "$n" -gt $N ] && break; sleep 0.3; done
		N=$n; grep -a "DeskBot.*tool: " $O/log.txt | tail -1 > $O/state.txt
	fi
	grep -qE "$2" $O/state.txt && is "$1" 1 || is "$1" 0
}
heard() { # name, a line of the pretend server, how often
	for _ in $(seq 60); do [ "$(grep -cE "$2" $O/mock.txt)" -ge "${3:-1}" ] && { is "$1" 1; return; }; sleep 0.5; done
	sort $O/mock.txt | uniq -c > $O/state.txt; is "$1" 0
}
upon() { for _ in $(seq 60); do top | grep -qE "$1" && return; sleep 0.3; done; return 1; }
may() { # the phone's own question: the picture's name, the check's
	local a b c d
	upon GrantPermissions
	for _ in 1 2 3 4 5 6 7 8; do # (it is there long before it can be read)
		sleep 2; adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1
		read -r a b c d <<<"$(adb shell cat /sdcard/ui.xml | tr '>' '\n' | grep -iE 'text="(while using the app|only this time)"' | head -1 | grep -oE 'bounds="\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]"' | grep -oE "[0-9]+" | paste -sd' ')"
		[ -n "${d:-}" ] && break
		# (this machine is so slow that the phone gives its own question up: "isn't responding", "Wait")
		read -r a b c d <<<"$(adb shell cat /sdcard/ui.xml | tr '>' '\n' | grep 'text="Wait"' | head -1 | grep -oE 'bounds="\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]"' | grep -oE "[0-9]+" | paste -sd' ')"
		[ -n "${d:-}" ] && adb shell input tap $(((a + c) / 2)) $(((b + d) / 2)); d=
	done
	pic $1
	[ -n "${d:-}" ] && is "$2" 1 || { is "$2" 0; return; }
	adb shell input tap $(((a + c) / 2)) $(((b + d) / 2))
}
IFS=x read -r W H < <(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1)
X=$((W - 12)) Y=$((H * 58 / 100))

# (they fetch their settings in the middle of it, and for ten seconds nothing else runs)
for p in com.google.android.gms com.google.android.googlequicksearchbox com.google.android.adservices.api com.android.vending; do
	adb shell pm disable-user --user 0 $p 2>&1 | sed 's/^/        /'
done
adb logcat -c; adb logcat -v time > $O/log.txt & LOG=$!
chmod +x out/mock
# (how often it wants a code, how often it answers, how long: the emulator is slow)
MOCK=
if [ $PART = talk ]; then out/mock 10.0.2.2 3 2 90 > $O/mock.txt 2>&1 & MOCK=$!; fi
voice() { [ -n "$MOCK" ] && { kill $MOCK; wait $MOCK 2>/dev/null; }; out/mock 10.0.2.2 0 1 250 >> $O/mock.txt 2>&1 & MOCK=$!; }
[ $PART = hands ] && voice
# (what it understands, what it does before it answers)
eyes() { [ -n "$MOCK" ] && { kill $MOCK; wait $MOCK 2>/dev/null; }; out/mock 10.0.2.2 0 "$1" 50 "$2" "${3:-}" >> $O/mock.txt 2>&1 & MOCK=$!; sleep 1; }
[ $PART = helps ] && eyes 1 "tắt mày đi"
[ $PART = eyes ] && eyes 1 "nhìn cái này đi" '{"name":"self.camera.take_photo","arguments":{"question":"cái gì đây"}}'
adb install -r -g out/DeskBot.apk || exit 1
# (the camera is asked for when it is needed; taken back before anything runs)
[ $PART = eyes ] && adb shell pm revoke $A android.permission.CAMERA
[ $PART = helps ] && for p in ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION; do adb shell pm revoke $A android.permission.$p; done
adb shell cmd role add-role-holder android.app.role.ASSISTANT $A
wait_for "island" 60
adb shell appops set $A SYSTEM_ALERT_WINDOW ignore; sleep 1
[ $PART = look ] && soon "waits for the permission" "no island" 20
# (it hears nothing at all, and a tap takes its time here)
conf zeros ok; conf hold 1500; conf sass 0; conf random 0
# (the answers are what is looked at here, however long the emulator takes)
conf soon 40; conf stay 6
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
check "what was heard is there" "mood (Think|Show).*words true"
fits "the live layer is no larger than the head"; settled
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
# (only whether the script works: a phone is something else)
./measure.sh 3 | tee $O/measure.txt | sed 's/^/        /'
[ "$(grep -cE "^(off|auto|gpu) .*[0-9]+/[0-9]+/[0-9]+" $O/measure.txt)" = 3 ] && is "it can be measured" 1 || is "it can be measured" 0
adb shell appops set $A SYSTEM_ALERT_WINDOW ignore; sleep 1.5; check "goes when it is forbidden" "no island"
adb shell appops set $A SYSTEM_ALERT_WINDOW allow; wait_for "pictures On" 40; check "and comes back" "pictures On"
adb shell dumpsys meminfo $A | grep -E "TOTAL PSS|Graphics:|Native Heap:|Java Heap:" | sed 's/^ */        /'

elif [ $PART = talk ]; then
one_network
adb shell input tap $X $Y; wait_for "feeling attentive.*words true" 40
# (just started, its network may not be there yet: it says so, and is asked again)
grep -aqE "DeskBot.*talk: không (tới được|có mạng)" $O/log.txt && { echo "        (no network at first)"; wait_for "mood Idle"; adb shell input tap $X $Y; wait_for "feeling attentive.*words true" 40; }
check "a new device shows its code" "mood Speak, feeling attentive.*words true"; pic 13-code
wait_for "feeling celebrating" 40; check "the code was typed in" "feeling celebrating"
wait_for "mood Idle" 40; check "and it rests" "mood Idle"
adb shell input tap $X $Y; soon "a tap: it listens" "mood (Listen|Think|Show|Speak)"
# (which one is drawn by lot: react.rs; these two it has without words)
soon "it answers, with the feeling of its words" "mood Speak, feeling (?!neutral|attentive)[a-z]+,.*words true"; pic 15-answers
adb shell dumpsys audio | sed -n '/Audio Focus stack/,/^$/p' > $O/focus.txt
grep -q "$A" $O/focus.txt && is "others are quiet" 1 || is "others are quiet" 0
soon "then it listens again" "mood (Listen|Think|Show)" 120
wait_for "mood Speak" 60; settled
adb shell input tap $X $Y; soon "a tap cuts the answer" "mood Listen"
sleep 1; settled; adb shell input tap $X $Y; soon "and one more ends the talk" "mood Idle"
sleep 1; adb shell dumpsys audio | sed -n '/Audio Focus stack/,/^$/p' > $O/focus.txt
grep -q "$A" $O/focus.txt && is "others may sound again" 0 || is "others may sound again" 1
adb shell cmd appops get $A RECORD_AUDIO | sed 's/^/        /'
adb shell cmd appops get $A RECORD_AUDIO | grep -q running && is "the microphone is closed" 0 || is "the microphone is closed" 1
adb shell input swipe $X $Y $X $Y 6000 & SW=$!
soon "a finger that stays: it listens" "mood Listen" 15; wait $SW
soon "let go: it thinks" "mood (Think|Show)"
say face @STOP; wait_for "mood Idle"
# (it reads what it was sent only when its own sentence is over)
for _ in $(seq 50); do grep -qx "listen stop manual" $O/mock.txt && break; sleep 0.4; done
sort $O/mock.txt | uniq -c | sed 's/^/        /'
for l in "hello" "listen start auto" "abort" "listen stop auto" "listen start manual" "listen stop manual" "mcp"; do
	grep -qx "$l" $O/mock.txt && is "the server heard: $l" 1 || is "the server heard: $l" 0
done
grep -E "DeskBot.*(mic|speaker|talk|ws):" $O/log.txt | sed 's/^.*DeskBot *([ 0-9]*): /        /'
grep -q "mic: heard after" $O/log.txt && is "sound from the microphone" 1 || is "sound from the microphone" 0
grep -q "speaker: open" $O/log.txt && is "a loudspeaker" 1 || is "a loudspeaker" 0
adb shell dumpsys meminfo $A | grep -E "TOTAL PSS|Graphics:|Native Heap:|Java Heap:" | sed 's/^ */        /'

elif [ $PART = eyes ]; then
one_network
# the first time the phone asks whether it may; that question is the system's own.
# (all of it takes its time on this machine)
say test conf soon 30
adb shell input tap $X $Y
may 30-may "the phone asks before the camera opens"
adb shell dumpsys package $A | grep -q "android.permission.CAMERA: granted=true" && is "and the user allows it" 1 || { is "and the user allows it" 0; adb shell pm grant $A android.permission.CAMERA; }
upon "/.Look" && sleep 1.5; pic 31-finder
for _ in $(seq 60); do state | grep -q "mood Speak" && break; sleep 0.4; done
soon "the picture is taken by itself, and then it answers" "mood Speak"; pic 32-seen
heard "somebody looked at it" "vision jpeg cái gì đây"
heard "the AI is told what is on it" "used .*cái cốc xanh"
top | grep -q "/.Look" && is "the finder is gone" 0 || is "the finder is gone" 1
adb shell dumpsys media.camera > $O/camera.txt; [ "$(grep -A1 "^Active Camera Clients" $O/camera.txt | tail -1)" = "[]" ] && grep -q "CONNECT device" $O/camera.txt && is "the camera is closed" 1 || is "the camera is closed" 0
say face @STOP; wait_for "mood Idle"; sleep 1
# too long for the server: it is told so, the answer is on the screen then
say test conf soon 2
eyes 1 "nhìn cái này đi" '{"name":"self.camera.take_photo","arguments":{"question":"lâu quá"}}'; wait_for "mood Idle"; settled
adb shell input tap $X $Y; heard "not yet, it is told" "used .*pending"
asks "then the answer is on the screen" "asks.*Xong.*Hỏi tiếp.*Chép"; pic 32b-late; press Xong
say face @STOP; wait_for "mood Idle"; wait_card "no card" 20; say test conf soon
# a touch beside it: no picture
eyes 1 "nhìn cái này đi" '{"name":"self.camera.take_photo","arguments":{"question":"gì nữa đây"}}'; wait_for "mood Idle"; settled
adb shell input tap $X $Y; upon "/.Look"; adb shell input keyevent BACK
heard "back: it is told that nobody took one" "used .*người dùng không chụp"
grep -q "gì nữa đây" $O/mock.txt && is "and nothing was sent" 0 || is "and nothing was sent" 1
say face @STOP; wait_for "mood Idle"; sleep 1
# another app shares something: words, then a picture
adb shell am start -a android.intent.action.SEND -t text/plain -n $A/.Share --es android.intent.extra.TEXT "'mai 9h họp với Lan ở quán cà phê'" >/dev/null
asks "words that are shared: what to do with them" "asks.*Nói chuyện về nó.*Nhắc t.*Ghi lại"; pic 33-words
press "Ghi lại"; soon "they are written down" "mood Speak.*words true"; wait_for "mood Idle" 40
tool self.note '{"action":"list"}'; grep -q "họp với Lan" $O/tool.txt || sleep 2; grep -aq "họp với Lan" $O/log.txt $O/tool.txt && is "and there" 1 || is "and there" 0
eyes 1 "tóm tắt cái này đi" '{"name":"self.phone.shown","arguments":{}}'
adb shell am start -a android.intent.action.PROCESS_TEXT -t text/plain -n $A/.Share --es android.intent.extra.PROCESS_TEXT "'Cá voi xanh nặng tới 150 tấn'" >/dev/null
asks "words that were marked" "asks.*Nói chuyện về nó"; press "Nói chuyện về nó"; soon "it listens" "mood (Listen|Think|Show|Speak)"; pic 34-listens
heard "and the AI reads them when it is asked" "used .*150 tấn"
say face @STOP; wait_for "mood Idle"; sleep 1
adb push $O/31-finder.png /sdcard/Pictures/share.png >/dev/null; adb shell content call --uri content://media --method scan_volume --arg external_primary >/dev/null 2>&1; sleep 1
ID=$(adb shell "content query --uri content://media/external/images/media --projection _id --where \"_display_name='share.png'\"" | grep -oE "_id=[0-9]+" | tail -1 | cut -d= -f2)
adb shell am start -a android.intent.action.SEND -t image/png -n $A/.Share --grant-read-uri-permission -d "content://media/external/images/media/$ID" --eu android.intent.extra.STREAM "content://media/external/images/media/$ID" 2>&1 | sed 's/^/        /'
wait_card "Trong ảnh có gì" 30 || { # (this shell may not hand over a picture here: straight to the card then)
	echo "        (not through Share.java)"; say "test event shared '{\"jpeg\":\"/9j/4AAQSkZJRgABAQAAAQABAAD/2Q==\"}'"; }
asks "a picture that is shared" "asks.*Trong ảnh có gì.*Đọc chữ"; pic 35-picture; press "Đọc chữ trong ảnh"
heard "it is looked at" "vision jpeg 只输出图片中的文字原文"
asks "what it says, to read and to copy" "asks.*Xong.*Hỏi tiếp.*Chép"; pic 36-answer
press "Hỏi tiếp"; asks "one more question" "field"; keys "typed"; adb shell input text "mau%sgi"; sleep 0.5; press Xong
heard "about the same picture" "vision jpeg mau gi"; asks "and its answer" "asks.*Chép"; press Chép; wait_for "mood Idle" 40
wait_card "no card" 20; check "no card is left" "no card"
# saying instead of typing
eyes 1 "nhắc t mai 9h mua sữa"
say test write; asks "a field, and what is easier to touch" "field.*Nhìn giúp t.*Phiên dịch.*Nói.*Gửi"; pic 37-write; keys "its keyboard"
N=$(grep -c "^abort" $O/mock.txt); press Nói; soon "it listens for the field" "mood (Listen|Think)"
heard "what is said is not answered" "^abort" $((N + 1)); sleep 1; pic 38-said
press Gửi; soon "it is taken like typed words" "mood Speak.*words true"; pic 39-taken; wait_for "mood Idle" 40
tool self.note '{"action":"list"}'; sleep 2; grep -aq "mua sữa" $O/log.txt $O/tool.txt && is "and done" 1 || is "and done" 0
# a talk of another kind
eyes 1 "bắt đầu đi"
say test write; asks "the field again" "field.*Phiên dịch"; keys "and the keyboard"; press "Phiên dịch"; soon "an interpreter" "mood (Listen|Think|Show|Speak).*words true"
# (a picture of something that moves can take the emulator 8 s: longer than an answer)
soon "it answers" "mood Speak"; pic 40-role; say face @STOP; wait_for "mood Idle"
say test write; asks "it can be ended" "field.*Thôi phiên dịch"; keys "and the keyboard again"; press "Thôi phiên dịch hai chiều"; wait_for "mood Idle" 40
sort $O/mock.txt | uniq -c | sed 's/^/        /'
adb shell dumpsys meminfo $A | grep -E "TOTAL PSS|Graphics:|Native Heap:|Java Heap:" | sed 's/^ */        /'

elif [ $PART = helps ]; then
# where the user is: the phone asks the first time, then it knows
adb emu geo fix 106.70098 10.77653 >/dev/null
tool self.phone.where '{}'; may 40-may "the phone asks before it says where it is"
says "then it knows" "10\.776.*106\.70"
adb shell dumpsys package $A | grep -q "ACCESS_FINE_LOCATION: granted=true" && is "and the user allows it" 1 || is "and the user allows it" 0
say test write "t đang ở đâu"; for _ in $(seq 30); do state | grep -q "words true" && break; top | grep -qiE "maps|chrome|browser|resolver" && break; sleep 0.4; done; pic 41-here
adb shell input keyevent HOME; wait_for "mood Idle" 60; sleep 1
# it scrolls by itself (the settings hide all that floats, but move)
adb shell am start -W -a android.settings.SETTINGS >/dev/null; sleep 1.5
seen() { tool self.phone.screen '{"action":"read"}'; says "$1" '"app' >/dev/null; sed 's/.*tool: //' $O/state.txt | cut -c1-1500; }
A1=$(seen "it reads"); tool self.phone.screen '{"action":"auto","each":2,"minutes":5}'; says "it scrolls by itself" "scrolling.*settings"
sleep 5; A2=$(seen "it reads again"); [ -n "$A2" ] && [ "$A1" != "$A2" ] && is "and the list has moved" 1 || is "and the list has moved" 0; pic 42-scrolled
adb shell input keyevent HOME; sleep 7
tool self.phone.screen '{"action":"stop"}'; says "in another app it does not" "có đang lướt đâu"
adb shell am start -W -a android.intent.action.SHOW_ALARMS >/dev/null; sleep 1.5; settled
tool self.phone.screen '{"action":"auto","each":30}'; says "again, elsewhere" "scrolling"; sleep 1; settled
adb shell input tap $X $Y; soon "a touch ends it, and is no talk" "mood Speak.*words true"; pic 43-enough
tool self.phone.screen '{"action":"stop"}'; says "it did" "có đang lướt đâu"
adb shell input keyevent HOME; wait_for "mood Idle" 60; sleep 1
# its microphones
tool self.talk '{"action":"mics"}'; grep -q "bottom" $O/tool.txt && is "it knows its microphones" 1 || { is "it knows its microphones" 0; cat $O/tool.txt; }
tool self.talk '{"action":"mic","which":"bluetooth"}'; grep -q "không thấy mic tai nghe bluetooth" $O/tool.txt && is "one that is not there is not taken" 1 || is "one that is not there is not taken" 0
tool self.talk '{"action":"mic","which":"bottom"}'; grep -q "mic dưới" $O/tool.txt && is "one is chosen" 1 || is "one is chosen" 0
tool self.talk '{"action":"replay"}'; grep -q "chưa có câu nào" $O/tool.txt && is "nothing was said yet: nothing to play" 1 || is "nothing was said yet: nothing to play" 0
# told to go: it answers that, and lies still
settled; adb shell input tap $X $Y; soon "it answers" "mood Speak" 60; wait_for "still true" 60; check "then it lies still" "mood (Idle|Show).*still true"; pic 44-still
grep -qE "mic: bottom, device [1-9]" $O/log.txt && is "it was heard with that one" 1 || { is "it was heard with that one" 0; grep -a "mic: " $O/log.txt | tail -3; }
[ "$(grep -c "^listen start" $O/mock.txt)" = 1 ] && is "and nobody listens any more" 1 || is "and nobody listens any more" 0
conf mic_from auto
# a lecture: written down until somebody touches it, answered by nobody
N1=$(grep -c "^abort" $O/mock.txt); eyes 3 "mai nop bai chuong hai"; tool self.talk '{"action":"write","to":"note"}'; says "it begins to write" "ghi chú"
heard "sentence after sentence" "^abort" $((N1 + 3)); check "it only listens" "mood Listen"; pic 45-writes; settled
adb shell input tap $X $Y; asks "a touch ends it: what to do with it" "asks.*Nói chuyện về nó"; pic 46-written; press "Để sau"
wait_card "no card" 20; tool self.note '{"action":"read","id":1}'; says "all of it is in a note" "mai nop bai chuong hai\. mai nop bai chuong hai\. mai nop bai chuong hai"
wait_for "mood Idle" 40
# the screen as a picture
eyes 0 "x"; tool self.phone.screen '{"action":"look","question":"đang mở gì"}'; says "it looks at the screen" "cái cốc xanh"
grep -a "DeskBot.*shot:" $O/log.txt | tail -2 | cut -c1-200 | sed 's/^/        /'
adb shell dumpsys meminfo $A | grep -E "TOTAL PSS|Graphics:|Native Heap:|Java Heap:" | sed 's/^ */        /'

elif [ $PART = cards ]; then
one_network
# the machines: a computer behind its agent (2222), a root shell (2223)
D=$(mktemp -d) C=$D/home/.local/share/deskbot-claude
mkdir -p $D/bin $D/home/.config/j2-pc $C/venv/bin $C/voice; touch $C/voice/x.onnx
printf 'hi | says hi | echo hi $1\n' > $D/home/.config/j2-pc/commands
cat > $D/bin/sudo <<'X'
#!/bin/bash
[ "$1" = -A ] && shift
[ "$($SUDO_ASKPASS)" = hunter22 ] || { echo "sudo: 3 incorrect password attempts" >&2; exit 1; }
exec "$@"
X
cat > $C/venv/bin/python <<'X'
#!/bin/bash
# plays Claude's part, and the voice on the computer
case "$*" in *deskbot-say*) cat >/dev/null; head -c 320000 /dev/urandom; exit ;; esac
# (it remembers when the line was cut, like the real one)
[ -s $HOME/state ] && cat $HOME/state || echo '{"ev":"sessions","list":[]}'
while read -r l; do
	n=$(sed -n 's/.*"n":\([0-9]*\).*/\1/p' <<<"$l")
	re() { echo "{\"ev\":\"re\",\"n\":$n,\"ok\":true,\"sid\":\"s1\",\"text\":\"$1\"}"; }
	case "$l" in
	*'"op":"start"'*)
		re opened
		q='{"ev":"ask","id":"q1","sid":"s1","name":"deskbot","title":"Claude hỏi","questions":[{"q":"Mắt lúc nghe nên là kiểu nào?","options":[{"label":"Nghiêng đầu","note":"một mắt to, một mắt nhỏ"},{"label":"Giọt nước","note":"rung theo giọng"},{"label":"Đổi màu"}]},{"q":"Thử trên máy nào?","many":true,"options":[{"label":"Ace 6"},{"label":"V50S"},{"label":"J2"}]}]}'
		echo "{\"ev\":\"sessions\",\"list\":[{\"sid\":\"s1\",\"name\":\"deskbot\",\"state\":\"wait\",\"asks\":[\"q1\"],\"ask\":$q}]}" | tee $HOME/state; echo "$q" ;;
	*'"op":"answer"'*)
		echo "$l" >> $HOME/answers
		echo '{"ev":"sessions","list":[{"sid":"s1","name":"deskbot","state":"done","say":"Đã sửa xong ba lỗi, test xanh hết.","text":"Đã sửa xong ba lỗi, test xanh hết.","asks":[]}]}' | tee $HOME/state
		echo '{"ev":"done","name":"deskbot","say":"Đã sửa xong ba lỗi, test xanh hết."}' ;;
	*) re '' ;;
	esac
done
X
# the pet on the computer: thinks, and does what it is told
mkdir -p $D/home/.local/bin; cat > $D/home/.local/bin/island <<X
#!/bin/bash
[ "\$1" = think ] || { echo "\$*" >> $D/orders; echo "Âm lượng 30%"; exit; }
q=\$(cat); case "\$q" in *Settings*) echo "LỆNH: mở settings" ;; *"trời xanh"*) echo "Vì không khí tán xạ ánh sáng xanh mạnh hơn." ;; *) echo "island: Claude im re"; exit 1 ;; esac
X
chmod +x $D/bin/sudo $C/venv/bin/python $D/home/.local/bin/island
ssh-keygen -qt ed25519 -N '' -f $D/host
KEY=$(adb shell dumpsys activity service $S test key | tr -d '\r' | grep -oE "ssh-ed25519 .*")
[ -n "$KEY" ] && is "it has a key of its own" 1 || is "it has a key of its own" 0
serve() { # name, port, what stands before the key
	echo "$3$KEY" > $D/$1.keys
	printf '%s\n' "ListenAddress 127.0.0.1:$2" "HostKey $D/host" "AuthorizedKeysFile $D/$1.keys" "PidFile none" \
		"StrictModes no" "UsePAM no" "PasswordAuthentication no" > $D/$1.conf
	"$(PATH=$PATH:/usr/sbin command -v sshd)" -D -e -f $D/$1.conf 2> $O/sshd-$1.txt & MOCK="$MOCK $!"
}
serve agent 2222 "restrict,command=\"env HOME=$D/home PATH=$D/bin:$PATH bash $(cd .. && pwd)/pc/j2-pc-agent\" "
serve shell 2223 ""
for m in pc:2222 v50s:2223 j2:2223; do
	conf ${m%:*}.at 10.0.2.2:${m#*:}; conf ${m%:*}.host "$(cut -d' ' -f2 $D/host.pub)"; conf ${m%:*}.user "$(id -un)"
done
adb shell dumpsys activity service $S test reach > $O/state.txt; sed 's/^/        /' $O/state.txt
[ "$(grep -c ": ok" $O/state.txt)" = 3 ] && is "it reaches all three" 1 || is "it reaches all three" 0

there() { if [ "$1" = no ]; then [ ! -e "$3" ]; else [ -e "$3" ]; fi && is "$2" 1 || is "$2" 0; }
shell() { tool self.machine.shell "{\"machine\":\"$1\",\"command\":\"$2\"}"; }

shell v50s "uname -a"; says "what only looks runs at once" "exit.*0.*Linux"
asks "its result is on the screen" "card: runs"; pic 20-result
shell v50s "mkdir -p $D/made && echo xin > $D/made/a"; asks "what changes something asks" "asks.*Không.*Sửa.*\[Chạy\]"; pic 21-asks
there no "nothing is done before" $D/made; press Chạy; says "a touch: it runs" 'exit[^0-9]*0'; there yes "it was done" $D/made/a
shell j2 "rm -r $D/made"; asks "what is dangerous must be held" "Giữ để chạy"; pic 22-danger
press Sửa; asks "a field to write in" "field"; press Thôi; asks "back to the question" "Giữ để chạy"
press "Giữ để chạy"; sleep 1; there yes "a short touch does nothing" $D/made; card | grep -q asks && is "and it still asks" 1 || is "and it still asks" 0
press "Giữ để chạy" 2700 & sleep 2; pic 22b-held; wait $!; says "held: it runs" 'exit[^0-9]*0'; there no "it was done" $D/made
shell v50s "touch $D/x"; asks "asks" "Sửa"; press Sửa; asks "a field to write in" "field"; keys "with a keyboard"; adb shell input text yz; sleep 1; pic 23-edit
press Xong; asks "asked again, with the new text" "\[Chạy\]"; pic 23b-again; there no "not run yet" $D/xyz; press Chạy
says "then it runs" 'exit[^0-9]*0'; there yes "the new text" $D/xyz; there no "not the old one" $D/x
shell j2 "touch $D/no"; asks "asks" "Không"; press Không; says "no means no" "từ chối"; there no "nothing was done" $D/no
# the phone's own network goes for a moment
adb shell svc data disable; sleep 2; shell v50s "echo still here"; sleep 3; adb shell svc data enable
says "no network for a moment: it waits" "still here"
as_root() {
	tool self.pc.shell "{\"command\":\"sudo touch $D/root\"}"; asks "the computer too" "asks"
	if card | grep -q "Giữ"; then press "Giữ để chạy" 2700; else press Chạy; fi
	asks "sudo wants a password" "field.*Gửi"; keys "with a keyboard"; adb shell input text wrong; press Gửi; sleep 2
	asks "a wrong one: once more" "field.*Gửi"; keys "and the keyboard too"
}
as_root; adb shell input text wrong; press Gửi; says "wrong again: it gives up" "sudo sai"; there no "nothing was done" $D/root
as_root; adb shell input text hunter22; sleep 0.5; pic 24-password; press Gửi; says "then it runs" 'exit[^0-9]*0'; there yes "it was done" $D/root
grep -qa hunter22 $O/log.txt && is "the password is written down nowhere" 0 || is "the password is written down nowhere" 1
shell j2 "for i in 1 2 3 4 5; do echo dòng \$i; sleep 2; done"; asks "asks" "asks"
if card | grep -q "Giữ"; then press "Giữ để chạy" 2700; else press Chạy; fi
asks "what runs is seen" "runs.*Dừng"; press Ẩn; sleep 1.5; card | grep -q "no card" && is "hidden while it runs" 1 || is "hidden while it runs" 0
says "it is over, and seen again" "dòng 5"; asks "with its result" "runs.*Ẩn"
shell j2 "for i in 1 2 3 4 5; do echo dòng \$i; sleep 1; done; sleep 71"; asks "asks" "asks"
if card | grep -q "Giữ"; then press "Giữ để chạy" 2700; else press Chạy; fi
sleep 3; asks "what runs is seen" "runs.*Dừng"; pic 25-runs; press Dừng; says "and is stopped" "dòng 1"
tool self.claude.start '{"text":"sửa lỗi đi","project":"deskbot"}'; says "Claude is started" "opened"
asks "Claude asks" "Nghiêng đầu.*Để sau"; pic 26-options; press "Để sau"; sleep 1; card | grep -q asks && is "put aside" 0 || is "put aside" 1
tool self.claude.control '{"action":"show_question"}'; says "called back" "waiting_on_screen"; asks "it is there again" "Giọt nước"
pkill -f "$C/venv/bin/python"; sleep 1; asks "the line was cut: it asks again" "Giọt nước"; press "Giọt nước"
asks "the second question" "Ace 6.*Xong"; press "Ace 6"; press J2; sleep 0.5; pic 26b-many; press Xong
wait_for "mood Speak.*words true" 40; check "it says when Claude is done" "mood Speak, feeling attentive.*words true"; pic 27-news
grep -q "Giọt nước.*Ace 6, J2" $D/home/answers && is "Claude has the answers" 1 || { is "Claude has the answers" 0; cat $D/home/answers; }
wait_for "mood Idle" 60
tool self.claude.read '{"aloud":true}'; says "read aloud" "tự đọc to"; wait_for "mood Speak" 30; check "it does" "mood Speak"; sleep 1; pic 27b-aloud &
sleep 0.5
adb shell input tap $X $Y; wait_for "mood Idle" 12; check "a touch: quiet" "mood Idle"
adb shell am start -W -a android.intent.action.SHOW_ALARMS >/dev/null; shell v50s "touch $D/t"; asks "asks" "asks"
adb shell cmd window user-rotation lock 1; sleep 3; asks "it asks on its side too" "asks"; pic 28-wide
press Không; says "no" "từ chối"; adb shell cmd window user-rotation lock 0; adb shell input keyevent HOME; sleep 2
tool self.phone.app '{"action":"open","name":"settings"}'; says "it opens an app" "opened"; sleep 1.5
top | grep -qi settings && is "it is there" 1 || { is "it is there" 0; top; }
tool self.phone.app '{"action":"home"}'; says "home" "ok"; sleep 1; top | grep -qi settings && is "and home" 0 || is "and home" 1
tool self.phone.alarm '{"action":"timer","seconds":300,"label":"trà"}'; says "a timer" "timer_seconds"; sleep 1; pic 29-timer
adb shell input keyevent HOME; sleep 1
say test write; asks "a field to ask in" "field.*Gửi"; keys "with a keyboard"; adb shell input text "'12*3+6'"; sleep 0.5; pic 29b-typed; press Gửi
wait_for "mood Speak.*words true" 30; check "a sum needs nobody else" "mood Speak.*words true"; pic 29c-sum
wait_for "mood Idle" 60
say test write "tại sao trời xanh"; soon "what is hard goes to Claude on the computer" "mood Speak.*words true"; pic 29d-claude; wait_for "mood Idle" 60
say test write "máy tính âm lượng 30"; soon "the computer's own pet is told" "mood Speak.*words true"
[ "$(cat $D/orders)" = "âm lượng 30" ] && is "word for word" 1 || is "word for word" 0; wait_for "mood Idle" 60
say test write "t cần vào Settings chỉnh vài thứ, m lo giùm"; for _ in $(seq 40); do top | grep -qi settings && break; sleep 0.3; done
top | grep -qi settings && is "Claude answers with something to do: it is done" 1 || is "Claude answers with something to do: it is done" 0
adb shell input keyevent HOME; sleep 1
say test write "mấy giờ rồi"; soon "what it knows by itself" "mood Speak.*words true"; wait_for "mood Idle" 60
say test write "khi về nhà nhắc t tưới cây"; soon "what waits for something to happen" "mood Speak.*words true"; pic 29e-waits; wait_for "mood Idle" 60
say test event home; soon "it rings when it does" "mood Speak.*words true"; pic 29f-home; wait_for "mood Idle" 60
tool self.memory '{"action":"remember","text":"xe để ở tầng B2"}'; says "it keeps what it is told" "remembered"
tool self.memory '{"action":"recall","text":"xe để đâu"}'; says "and knows it again" "tầng B2"
tool self.brief '{}'; says "the day in one piece" "battery"
wait_for "mood Idle" 40
adb shell input keyevent SLEEP; sleep 1
shell v50s "uname"; says "locked: nothing runs" "khoá"; adb shell input keyevent WAKEUP; adb shell wm dismiss-keyguard; sleep 1
wait_card "no card" 40; check "no card is left" "no card"
adb shell dumpsys meminfo $A | grep -E "TOTAL PSS|Graphics:|Native Heap:|Java Heap:" | sed 's/^ */        /'

else
# what it offers
say "test event notice '{\"app\":\"Zalo\",\"title\":\"Lan\",\"text\":\"mai 8h cà phê nhé\",\"can_reply\":true}'"
soon "a date in a message: it offers to remind" "mood Speak, feeling curious.*offers [1-9]"; pic 12-offer; settled
adb shell input tap $X $Y; soon "a touch takes it" "mood Speak, feeling attentive.*words true, offers 0"; pic 12b-taken
wait_for "mood Idle" 40
# (each tap is a program that starts first: on a slow emulator the second one comes
# too late, and it is a talk. That one is ended, and the server has its answer again)
for _ in 1 2 3 4 5; do
	adb shell "input tap $X $Y & sleep 0.12; input tap $X $Y; wait"
	for _ in $(seq 10); do card | grep -qE "field.*Gửi" && break 2; sleep 0.3; done
	echo "        (two single ones)"; say face @STOP; wait_for "mood Idle"; voice; sleep 2; settled
done
asks "two taps: a field to type in" "field.*Gửi"; keys "and a keyboard"; pic 12c-write
press Thôi; wait_card "no card" 20; check "and away with it" "no card"; say face @STOP; wait_for "mood Idle"
# (on a slow emulator the second of two taps may meet the pad while it grows. From
# here on none is held back)
SEEN=$(wc -l < $O/log.txt)
held() { tail -n +"$SEEN" $O/log.txt | grep -a -A4 "Untrusted touch" | cut -c1-300 | grep -a .; }
# the finger
adb shell screenrecord --bit-rate 8000000 --time-limit 45 /sdcard/try.mp4 & REC=$!
sleep 1
adb shell input tap $X $Y; soon "a tap wakes it" "mood (Listen|Think|Show|Speak)"
soon "it answers" "mood Speak.*words true" 40; pic 6b-speaks; settled
adb shell input tap $((W - 150)) $Y; soon "a tap on the bubble cuts it" "mood Listen" 20
fits "the live layer is as small as the head again"; settled
adb shell input tap $((W / 4)) $Y; sleep 1; check "a tap beside it is not for it" "mood Listen"
held && is "and the app there gets it" 0 || is "and the app there gets it" 1
adb shell input tap $X $Y; soon "a tap ends it" "mood Idle" 20; settled
# asked again: slowly it is only carried, flicked out over its edge it is told to stop
voice; sleep 2; adb shell input tap $X $Y; soon "asked again" "mood Speak.*words true" 60; settled
F=$((W * 82 / 100)); adb shell input swipe $F $Y $F $((Y + 240)) 900; sleep 1.2; check "carried along its edge it goes on" "mood Speak"; settled
P=$(state | grep -oE "at the right [0-9]+ of [0-9]+"); Y=$(echo "$P" | awk -v h="$H" '{print int(h * $4 / $6)}')
adb shell input swipe $F "$Y" $((W - 3)) $((Y + 15)) 130; soon "flicked out over its edge: enough" "mood Idle.*words false" 10; pic 6c-away
sleep 3; check "it stays quiet, and at its place" "mood (Idle|Show).*$P"
adb shell cmd appops get $A RECORD_AUDIO | grep -q running && is "and does not listen" 0 || is "and does not listen" 1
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
check "thrown" "mood (Idle|Show)"
wait $REC; adb pull /sdcard/try.mp4 $O/ >/dev/null
adb shell input keyevent ASSIST; soon "the phone's own way to call it" "mood (Listen|Think|Show|Speak)"
say face READY; wait_for "pictures On"

# everything else
Y3=$(state | sed -nE 's/.*at the (left|right) ([0-9]+) of ([0-9]+).*/\2 \3/p' | awk -v h="$H" '{print int(h * $1 / $2)}')
for k in BACK HOME APP_SWITCH HOME; do adb shell input keyevent $k; sleep 0.7; done
check "stays through the keys" "island: [0-9].*shown black"
adb shell cmd statusbar expand-notifications; sleep 1; pic 9-shade
adb shell cmd statusbar collapse; sleep 1
# (not with the settings: they hide all that floats) an icon at the bottom of the home screen
adb shell input keyevent HOME; sleep 1; T1=$(top)
for x in 15 38 61; do adb shell input tap $((W * x / 100)) $((H * 82 / 100)); sleep 2; T2=$(top); [ "$T1" != "$T2" ] && break; done; pic 10-app
[ -n "$T1" ] && [ "$T1" != "$T2" ] && is "the app under it is touched" 1 || is "the app under it is touched ($T1, $T2)" 0
held && is "no touch is held back" 0 || is "no touch is held back" 1
check "and it is not" "mood Idle"
adb shell am start -W -a android.intent.action.SHOW_ALARMS >/dev/null; sleep 1.5; check "it is over other apps" "shown black"
adb shell cmd window user-rotation lock 1; sleep 3; pic 11-wide
adb shell dumpsys window displays | grep -oE "cur=[0-9]+x[0-9]+" | head -1
check "away on its side" "hidden"
adb shell cmd window user-rotation lock 0; wait_for "pictures On"; sleep 1; pic 11b-upright
check "back upright" "shown black"
fi
state | sed 's/^ */        /'
kill $LOG $MOCK 2>/dev/null
grep -E " (DeskBot|AndroidRuntime) *\(|panic:" $O/log.txt | grep -vE "AndroidRuntime.*(START|Using default|Calling main|Shutting down|D/|I/)" | cut -c1-220 | tail -40
grep -q "Process: $A" $O/log.txt && is "it did not crash" 0 || is "it did not crash" 1
[ $BAD = 0 ] && echo "all fine" || echo "NOT fine"
exit $BAD
