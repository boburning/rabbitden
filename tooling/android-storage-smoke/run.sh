#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

: "${ANDROID_HOME:?Android SDK is required}"
sdk_bin="$ANDROID_HOME/build-tools/35.0.1"
android_jar="$ANDROID_HOME/platforms/android-35/android.jar"
fixture_package=io.github.boburning.rabbitden.storagesmoke
fixture_directory=/sdcard/Documents/RabbitDenFeasibility
fixture_text='Synthetic Android storage probe'
source_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cd "$scratch"
test "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" = 1
test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
adb shell getprop ro.build.fingerprint

# Build a debug-only fixture from the runner's Kotlin compiler and SDK tools.
kotlinc -version
kotlinc "$source_dir/StorageSmokeActivity.kt" -jvm-target 17 -include-runtime \
  -classpath "$android_jar" -d smoke.jar
"$sdk_bin/d8" --lib "$android_jar" --min-api 35 --output . smoke.jar
"$sdk_bin/aapt" package -f -M "$source_dir/AndroidManifest.xml" -I "$android_jar" -F unsigned.apk
"$sdk_bin/aapt" add unsigned.apk classes.dex
"$sdk_bin/zipalign" -f 4 unsigned.apk aligned.apk
RABBITDEN_SMOKE_KEY_PASSWORD=$(openssl rand -hex 16)
export RABBITDEN_SMOKE_KEY_PASSWORD
keytool -genkeypair -noprompt -keystore smoke.jks -storepass:env RABBITDEN_SMOKE_KEY_PASSWORD \
  -alias smoke -keyalg RSA -dname 'CN=RAbbitDen storage smoke' -validity 1
"$sdk_bin/apksigner" sign --ks smoke.jks --ks-pass env:RABBITDEN_SMOKE_KEY_PASSWORD \
  --out smoke.apk aligned.apk
unset RABBITDEN_SMOKE_KEY_PASSWORD
adb install smoke.apk
adb shell mkdir -p "$fixture_directory"
printf '%s\n' "$fixture_text" > fixture.txt
adb push fixture.txt "$fixture_directory/fixture.txt"

start() {
  adb shell am start -W -n "$fixture_package/.StorageSmokeActivity"
}

restart() {
  adb shell am force-stop "$fixture_package"
  if adb shell pidof "$fixture_package"; then
    echo 'The fixture process is still running after force-stop' >&2
    return 1
  fi
  start
  adb shell pidof "$fixture_package"
}

# Poll the real accessibility tree and return the center of a visible node.
find_control() {
  local label=$1
  for attempt in {1..15}; do
    if adb shell rm -f /sdcard/rabbitden-smoke-ui.xml &&
        adb shell uiautomator dump /sdcard/rabbitden-smoke-ui.xml >/dev/null &&
        adb exec-out cat /sdcard/rabbitden-smoke-ui.xml > ui.xml &&
        python3 - "$label" <<'PY'
import re
import sys
import xml.etree.ElementTree as ET

label = sys.argv[1].casefold()
root = ET.parse("ui.xml").getroot()
for node in root.iter("node"):
    if node.get("text", "").casefold() != label:
        continue
    x1, y1, x2, y2 = map(int, re.findall(r"\d+", node.attrib["bounds"]))
    if x2 > x1 and y2 > y1:
        print((x1 + x2) // 2, (y1 + y2) // 2)
        sys.exit(0)
sys.exit(1)
PY
    then
      return 0
    fi
    sleep 0.5
  done
  echo "Expected Android control or state: $label" >&2
  return 1
}

tap() {
  local location x y
  location=$(find_control "$1")
  read -r x y <<< "$location"
  adb shell input tap "$x" "$y"
}

start
find_control 'No selected folder'
adb shell input keyevent KEYCODE_ENTER
find_control 'Use this folder'
adb shell input keyevent KEYCODE_BACK
find_control 'Picker canceled'
restart
find_control 'No selected folder'
echo 'Android keyboard opened and canceled the picker without persisting a grant'

tap 'Choose folder'
tap 'Use this folder'
tap 'Allow'
find_control "Read fixture: $fixture_text"
restart
find_control "Read fixture: $fixture_text"
echo 'Android accepted touch input and reopened the retained tree in a fresh process'

tap 'Release access'
find_control 'Retained read access unavailable'
restart
find_control 'Retained read access unavailable'
echo 'Android reported loss of retained access after restart'
