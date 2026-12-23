#!/bin/bash
# The app without Gradle: Rust library, resources, Java, dex, zip.
#   android/build.sh            -> android/out/DeskBot-unsigned.apk
# Needs ANDROID_HOME (platform 36, build-tools) and ANDROID_NDK_HOME (r27+).
set -euo pipefail
cd "$(dirname "$0")"
: "${ANDROID_HOME:?}" "${ANDROID_NDK_HOME:?}"
PLATFORM=$ANDROID_HOME/platforms/android-36/android.jar
BT=$(ls -d "$ANDROID_HOME"/build-tools/3[56].* | sort -V | tail -1)
MIN=35
BIN=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
rm -rf out && mkdir -p out/classes out/zip/lib/arm64-v8a

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$BIN/aarch64-linux-android$MIN-clang
export CC_aarch64_linux_android=$BIN/aarch64-linux-android$MIN-clang
export CXX_aarch64_linux_android=$BIN/aarch64-linux-android$MIN-clang++
export AR_aarch64_linux_android=$BIN/llvm-ar
# 16 KB pages: phones of the next years want them
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C target-cpu=cortex-a76"
(cd native && cargo build --release --target aarch64-linux-android)
cp native/target/aarch64-linux-android/release/libdeskbot.so out/zip/lib/arm64-v8a/

"$BT/aapt2" compile --dir res -o out/res.zip
"$BT/aapt2" link -I "$PLATFORM" --manifest AndroidManifest.xml --min-sdk-version $MIN --target-sdk-version 36 \
	--version-code "${VERSION_CODE:-1}" --version-name "${VERSION_NAME:-dev}" --java out/gen -o out/base.apk out/res.zip
find src out/gen -name '*.java' > out/sources
javac -nowarn -Xlint:-options -source 17 -target 17 -bootclasspath "$PLATFORM" -d out/classes @out/sources
"$BT/d8" --release --lib "$PLATFORM" --min-api $MIN --output out/zip $(find out/classes -name '*.class')
cp out/base.apk out/raw.apk
# the library stays uncompressed: it is mapped from the file, not copied
(cd out/zip && zip -q ../raw.apk classes.dex && zip -q -0 ../raw.apk lib/arm64-v8a/libdeskbot.so)
"$BT/zipalign" -P 16 -f 4 out/raw.apk out/DeskBot-unsigned.apk
cp "$BT/lib/apksigner.jar" out/
ls -l out/DeskBot-unsigned.apk out/zip/lib/arm64-v8a/ out/zip/classes.dex
