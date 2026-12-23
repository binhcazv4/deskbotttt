#!/bin/bash
# The newest build of this branch from GitHub, signed here, onto the phone.
#   android/install.sh [run id]
# The key is made the first time and stays on this computer: without the same
# key the phone does not take an update.
set -euo pipefail
cd "$(dirname "$0")"
K=${DESKBOT_KEY_DIR:-$HOME/.config/deskbot-android}
REPO=$(git remote get-url origin | sed -E 's#.*github.com[:/]##; s#\.git$##')
RUN=${1:-$(gh run list -R "$REPO" --workflow android.yml --branch "$(git branch --show-current)" --status success --limit 1 --json databaseId --jq '.[0].databaseId')}
[ -n "$RUN" ] || { echo "no finished build" >&2; exit 1; }
umask 077
mkdir -p "$K"
if [ ! -s "$K/key.p12" ]; then
	head -c 24 /dev/urandom | base64 | tr -d '/+=\n' > "$K/password"
	keytool -genkeypair -keystore "$K/key.p12" -storetype PKCS12 -storepass:file "$K/password" -alias deskbot \
		-keyalg EC -groupname secp256r1 -validity 20000 -dname "CN=DeskBot" 2>/dev/null
	echo "new signing key: $K (keep a copy)"
fi
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
gh run download "$RUN" -R "$REPO" -n DeskBot-Android -D "$T"
java -jar "$T/apksigner.jar" sign --ks "$K/key.p12" --ks-type PKCS12 --ks-pass "file:$K/password" --ks-key-alias deskbot \
	--out "$T/DeskBot.apk" "$T/DeskBot-unsigned.apk" 2>/dev/null
java -jar "$T/apksigner.jar" verify "$T/DeskBot.apk" 2>/dev/null
mkdir -p out && mv "$T/DeskBot.apk" out/DeskBot.apk
ls -l out/DeskBot.apk | awk '{print $5 " bytes"}'
# the phone may ask on its screen: do not wait for ever
timeout 40 adb install --no-incremental -r out/DeskBot.apk || { echo "not installed: look at the phone's screen" >&2; exit 1; }
