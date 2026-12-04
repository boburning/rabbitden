#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

: "${ANDROID_HOME:?Android SDK is required}"
: "${ANDROID_NDK_HOME:?Android NDK r28c is required}"
apk=$(realpath -e -- "${1:?Select the debug APK}")
source_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cd "$scratch"
source "$source_dir/controls.sh"

package=io.github.boburning.rabbitden
test "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" = 1
test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
"$ANDROID_HOME/build-tools/37.0.0/zipalign" -c -P 16 4 "$apk"
unzip -p "$apk" lib/x86_64/librabbitden_desktop.so > native.so
"$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf" -lW native.so | python3 -c '
import sys

sections = [line.split() for line in sys.stdin if line.strip().startswith("LOAD ")]
if not sections or any(int(section[-1], 0) < 16384 for section in sections):
    sys.exit("The packaged app library does not have 16 KB ELF alignment")
'
adb install "$apk"
adb shell mkdir -p /sdcard/Documents/RAbbitDenAppProof/Reviewed
printf 'Synthetic metadata fixture\n' > fixture.txt
adb push fixture.txt /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes

start() {
  adb shell am start -W -n "$package/.MainActivity"
}
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard
start
find_control 'No folders added.'
tap 'Add folder'
if ! find_control 'RAbbitDenAppProof' 2 >/dev/null 2>&1; then
  if ! find_control 'Documents' 2 >/dev/null 2>&1; then
    tap 'Show roots'
    device=$(adb shell settings get global device_name | tr -d '\r')
    model=$(adb shell getprop ro.product.model | tr -d '\r')
    if [[ $device != null ]] && find_control "$device" 2 >/dev/null 2>&1; then
      tap "$device"
    else
      tap "$model"
    fi
  fi
  tap 'Documents'
fi
tap 'RAbbitDenAppProof'
tap 'Use this folder'
tap 'Allow'
find_control 'Evening.nes'
adb shell am force-stop "$package"
start
find_control 'Evening.nes'
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp fixture.txt -
echo 'The Android application retained its folder and listed unchanged content after restart.'
