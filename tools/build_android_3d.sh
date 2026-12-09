#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
sdk=${ANDROID_SDK_ROOT:-${ANDROID_HOME:-"$HOME/Android/Sdk"}}
tools="$sdk/build-tools/${JB_ANDROID_BUILD_TOOLS:-35.0.0}"
android_jar="$sdk/platforms/android-35/android.jar"
work="$root/build-android-3d"
out=${1:-"$root/dist/jumpyball-3d-android.apk"}
manifest="$root/android/remake/AndroidManifest.xml"
key="$work/debug.keystore"

test -f "$android_jar" && test -x "$tools/aapt2" || {
    printf '%s\n' 'Install Android SDK platforms;android-35 and build-tools;35.0.0.' >&2
    exit 1
}
mkdir -p "$work/classes" "$work/dex" "$(dirname -- "$out")"
if [ -n "${JB_WEB_DIR:-}" ]; then
    assets=$JB_WEB_DIR
else
    assets="$work/assets"
    sh "$root/tools/build_web_3d.sh" "$assets"
fi
test -s "$assets/jumpyball_3d.wasm"
javac --release 8 -classpath "$android_jar" -d "$work/classes" "$root/android/remake/MainActivity.java"
jar cf "$work/classes.jar" -C "$work/classes" .
"$tools/d8" --lib "$android_jar" --min-api 26 --output "$work/dex" "$work/classes.jar"
"$tools/aapt2" link --manifest "$manifest" -I "$android_jar" -A "$assets" \
    --min-sdk-version 26 --target-sdk-version 34 -o "$work/unsigned.apk"
jar uf "$work/unsigned.apk" -C "$work/dex" classes.dex
"$tools/zipalign" -f 4 "$work/unsigned.apk" "$work/aligned.apk"
if [ ! -f "$key" ]; then
    keytool -genkeypair -keystore "$key" -storepass android -keypass android \
        -alias androiddebugkey -dname 'CN=Android Debug' -keyalg RSA -keysize 2048 -validity 10000
fi
"$tools/apksigner" sign --ks "$key" --ks-key-alias androiddebugkey --ks-pass pass:android \
    --v4-signing-enabled false --out "$out" "$work/aligned.apk"
"$tools/apksigner" verify "$out"
printf '%s\n' "Android APK: $out"
