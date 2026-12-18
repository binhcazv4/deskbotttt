#!/bin/sh
set -eu
cd "$(dirname "$0")"
umask 077
for cmd in python3 arecord aplay; do command -v "$cmd" >/dev/null || { echo "Thiếu $cmd"; exit 1; }; done
python3 -c 'import ctypes,sys,websocket; assert sys.version_info >= (3,9); ctypes.CDLL("libopus.so.0")'
test -w /dev/fb0 || { echo "Không ghi được fb0"; exit 1; }
grep -qx j2-touch /sys/class/input/event*/device/name || { echo "Thiếu j2-touch"; exit 1; }
if [ "${1:-}" = --check ]; then arecord -l; aplay -l; exit; fi
flag=/data/arch-boot/no-shell
owned=0
if [ -x /usr/local/sbin/j2-shell ] && [ ! -e "$flag" ]; then
  touch "$flag"
  owned=1
fi
restore(){
  if [ "$owned" = 1 ]; then rm -f "$flag"; fi
}
trap restore EXIT
trap 'exit 1' HUP INT TERM
if pgrep -x cheip-shell >/dev/null; then
  test -e "$flag" || exit 1
  pkill -TERM -x cheip-shell
  sleep 2
  if pgrep -x cheip-shell >/dev/null; then echo "Cheip vẫn chạy"; exit 1; fi
fi
python3 -B deskbot.py
