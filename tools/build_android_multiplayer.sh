#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
sdk=${ANDROID_SDK_ROOT:-${ANDROID_HOME:-"$HOME/Android/Sdk"}}
ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-"$sdk/ndk/28.2.13676358"}}
tools="$sdk/build-tools/35.0.0"
android_jar="$sdk/platforms/android-35/android.jar"
app="$root/build-android/multiplayer/app"
work="$root/build-android/multiplayer/package"
out=${1:-"$root/dist/jumpyball-multiplayer-android.apk"}
key="$work/debug.keystore"

test -f "$android_jar" && test -x "$tools/aapt2" && test -x "$ndk/ndk-build" || {
    printf '%s\n' 'Install platforms;android-35, build-tools;35.0.0 and ndk;28.2.13676358.' >&2
    exit 1
}
JUMPYBALL_MULTIPLAYER=1 ANDROID_NDK_HOME="$ndk" sh "$root/tools/android_prepare.sh"
"$ndk/ndk-build" -C "$app" "-j${JOBS:-4}"

mkdir -p "$work/classes" "$work/dex" "$work/native/lib" "$(dirname -- "$out")"
find "$app/src/main/java" -name '*.java' -print0 |
    xargs -0 javac --release 8 -classpath "$android_jar" -d "$work/classes"
jar cf "$work/classes.jar" -C "$work/classes" .
"$tools/d8" --lib "$android_jar" --min-api 21 --output "$work/dex" "$work/classes.jar"
sed 's/<manifest xmlns:android/<manifest package="io.github.katamaran21.jumpyball.multiplayer" xmlns:android/' \
    "$app/src/main/AndroidManifest.xml" > "$work/AndroidManifest.xml"
"$tools/aapt2" compile --dir "$app/src/main/res" -o "$work/resources.zip"
"$tools/aapt2" link --manifest "$work/AndroidManifest.xml" -I "$android_jar" \
    -A "$app/src/main/assets" --min-sdk-version 21 --target-sdk-version 34 \
    --version-code 4 --version-name 1.4.1 -o "$work/unsigned.apk" "$work/resources.zip"
cp -R "$app/libs/." "$work/native/lib/"
jar u0f "$work/unsigned.apk" -C "$work/dex" classes.dex -C "$work/native" lib
"$tools/zipalign" -P 16 -f 4 "$work/unsigned.apk" "$work/aligned.apk"
if [ ! -f "$key" ]; then
    keytool -genkeypair -keystore "$key" -storepass android -keypass android \
        -alias androiddebugkey -dname 'CN=Android Debug' -keyalg RSA -keysize 2048 -validity 10000
fi
"$tools/apksigner" sign --ks "$key" --ks-key-alias androiddebugkey --ks-pass pass:android \
    --v4-signing-enabled false --out "$out" "$work/aligned.apk"
"$tools/apksigner" verify "$out"
printf '%s\n' "Android APK: $out"
