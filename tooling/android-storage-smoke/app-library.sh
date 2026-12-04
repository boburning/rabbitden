#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -Eeuo pipefail

: "${ANDROID_HOME:?Android SDK is required}"
: "${ANDROID_NDK_HOME:?Android NDK r28c is required}"
apk=$(realpath -e -- "${1:?Select the debug APK}")
source_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cd "$scratch"
source "$source_dir/controls.sh"

report_failure() {
  adb logcat -b crash -d -t 100 || true
  if [[ -s ui.xml ]]; then
    python3 - <<'PY'
import xml.etree.ElementTree as ET

for node in ET.parse("ui.xml").iter("node"):
    for attribute in ("text", "content-desc"):
        if node.get(attribute):
            print(node.get(attribute))
PY
  fi
}
trap report_failure ERR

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
adb shell svc power stayon true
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
echo 'Canceling the system tree picker'
tap 'Add folder'
find_control 'Use this folder'
cancel_folder_picker 'No folders added.'

pick_fixture() {
  tap 'Add folder'
  if ! find_control 'Reviewed' 2 >/dev/null 2>&1; then
    show_fixture_parent
    tap 'RAbbitDenAppProof'
  fi
  tap 'Use this folder'
  tap 'Allow'
  find_control 'Folder ready.'
}

show_fixture_parent() {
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
}

echo 'Indexing the synthetic folder'
pick_fixture
# Android WebView may combine a file name and its reported size in one node.
find_control 'Evening.nes' 15 contains
adb shell am force-stop "$package"
echo 'Verifying the retained folder after restart'
start
find_control 'Evening.nes' 15 contains
adb shell dumpsys activity permissions | python3 -c '
import re
import sys
from urllib.parse import unquote

tree = "content://com.android.externalstorage.documents/tree/primary:Documents/RAbbitDenAppProof"
for grant in re.split(r"(?m)^\s*UriPermission\{", sys.stdin.read())[1:]:
    uri = unquote(grant.splitlines()[0].split()[1])
    target = re.search(r"\btargetPkg=(\S+)", grant)
    persisted = re.search(r"\bpersisted=0x([0-9a-f]+)", grant)
    if uri == tree and target and target[1] == sys.argv[1] and persisted and int(persisted[1], 16) & 1:
        sys.exit(0)
sys.exit("Android did not report a persisted read grant for the selected tree")
' "$package"
adb shell am force-stop "$package"
adb shell mv /sdcard/Documents/RAbbitDenAppProof /sdcard/Documents/RAbbitDenAppMoved
echo 'Checking saved metadata while the source folder is unavailable'
start
find_control 'Evening.nes' 15 contains
find_control 'Folder access unavailable.' 15 contains
adb shell mv /sdcard/Documents/RAbbitDenAppMoved /sdcard/Documents/RAbbitDenAppProof
pick_fixture
find_control 'Evening.nes' 15 contains
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp fixture.txt -
echo 'The Android application handled picker cancellation, restart, unavailable access, and reconnect. The source bytes match.'
