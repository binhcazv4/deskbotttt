#!/bin/sh
# face cần glibc động (dlopen EGL/GLES của libhybris), không build static/musl được nữa
set -eu
"${CC:-arm-linux-gnueabihf-gcc}" -march=armv7-a -mfpu=neon -mfloat-abi=hard -O2 -s face.c -o face -ldl
