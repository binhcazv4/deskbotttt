#!/bin/bash
# Waits until the phone is unlocked, then installs out/DeskBot.apk (the phone asks on its screen).
#   android/when-unlocked.sh [minutes to wait]
cd "$(dirname "$0")"
END=$(( $(date +%s) + ${1:-30} * 60 ))
while [ "$(date +%s)" -lt $END ]; do
	S=$(timeout 8 adb shell 'dumpsys window | grep -m1 -o "isKeyguardShowing=[a-z]*"; dumpsys power | grep -m1 -o "mWakefulness=[A-Za-z]*"' 2>/dev/null)
	if [[ $S == *isKeyguardShowing=false* && $S == *mWakefulness=Awake* ]]; then
		timeout 60 adb install --no-incremental -r out/DeskBot.apk && exit 0
		echo "not confirmed in time, once more"
	fi
	sleep 4
done
echo "the phone was not unlocked"; exit 1
