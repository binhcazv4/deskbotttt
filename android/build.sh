#!/bin/bash
# The app without Gradle: Rust library, resources, Java, dex, zip.
#   android/build.sh            -> android/out/DeskBot-unsigned.apk
#   ABI=x86_64 android/build.sh    the same for an emulator
# Needs ANDROID_HOME (platform 36, build-tools) and ANDROID_NDK_HOME (r27+).
set -euo pipefail
cd "$(dirname "$0")"
: "${ANDROID_HOME:?}" "${ANDROID_NDK_HOME:?}"
PLATFORM=$ANDROID_HOME/platforms/android-36/android.jar
BT=$(ls -d "$ANDROID_HOME"/build-tools/3[56].* | sort -V | tail -1)
MIN=35
BIN=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
ABI=${ABI:-arm64-v8a}
case $ABI in
	arm64-v8a) T=aarch64-linux-android CPU="-C target-cpu=cortex-a76" ;;
	x86_64) T=x86_64-linux-android CPU= ;;
	*) echo "unknown ABI $ABI"; exit 1 ;;
esac
rm -rf out && mkdir -p out/classes "out/zip/lib/$ABI"

L=${T//-/_} U=$(tr a-z- A-Z_ <<<"$T")
export "CARGO_TARGET_${U}_LINKER=$BIN/$T$MIN-clang" "CC_$L=$BIN/$T$MIN-clang" "CXX_$L=$BIN/$T$MIN-clang++" "AR_$L=$BIN/llvm-ar"
# 16 KB pages: phones of the next years want them
export "CARGO_TARGET_${U}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384 $CPU"
(cd native && cargo build --release --target "$T")
cp "native/target/$T/release/libdeskbot.so" "out/zip/lib/$ABI/"
# (voice.rs OTA: an emulator must not be able to reach the real voice server)
if [ "$ABI" = x86_64 ] && grep -q tenclass "out/zip/lib/$ABI/libdeskbot.so"; then
	echo "the build for the emulator knows the real server" >&2; exit 1
fi

"$BT/aapt2" compile --dir res -o out/res.zip
"$BT/aapt2" link -I "$PLATFORM" --manifest AndroidManifest.xml --min-sdk-version $MIN --target-sdk-version 36 \
	--version-code "${VERSION_CODE:-1}" --version-name "${VERSION_NAME:-dev}" --java out/gen -o out/base.apk out/res.zip
find src out/gen -name '*.java' > out/sources
javac -nowarn --release 17 -classpath "$PLATFORM" -d out/classes @out/sources
"$BT/d8" --release --lib "$PLATFORM" --min-api $MIN --output out/zip $(find out/classes -name '*.class')
cp out/base.apk out/raw.apk
# the library stays uncompressed: it is mapped from the file, not copied
(cd out/zip && zip -q ../raw.apk classes.dex && zip -q -0 ../raw.apk "lib/$ABI/libdeskbot.so")
"$BT/zipalign" -P 16 -f 4 out/raw.apk out/DeskBot-unsigned.apk
cp "$BT/lib/apksigner.jar" out/
ls -l out/DeskBot-unsigned.apk "out/zip/lib/$ABI/" out/zip/classes.dex
