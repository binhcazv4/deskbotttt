#!/bin/sh
set -eu
"${ZIG:-zig}" cc -target arm-linux-musleabihf -mcpu=cortex_a7 -static -Os -s face.c -o face
