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

package=io.github.boburning.rabbitden
test "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" = 1
test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
trap 'if (( BASH_SUBSHELL == 0 )); then report_android_failure "$package"; fi' ERR
"$ANDROID_HOME/build-tools/37.0.0/zipalign" -c -P 16 4 "$apk"
unzip -p "$apk" lib/x86_64/librabbitden_desktop.so > native.so
"$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf" -lW native.so | python3 -c '
import sys

sections = [line.split() for line in sys.stdin if line.strip().startswith("LOAD ")]
if not sections or any(int(section[-1], 0) < 16384 for section in sections):
    sys.exit("The packaged app library does not have 16 KB ELF alignment")
'
build_control_driver
adb install "$apk"
install_control_driver "$package"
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
find_picker_control 'Use this folder'
cancel_folder_picker 'No folders added.'

open_fixture_picker() {
  tap 'Add folder'
  if ! find_picker_control 'Reviewed' 2 >/dev/null 2>&1; then
    show_fixture_parent
    tap_picker 'RAbbitDenAppProof'
  fi
  find_picker_control 'Use this folder'
}

allow_fixture() {
  tap_picker 'Use this folder'
  tap_picker 'Allow'
}

show_fixture_parent() {
  if ! find_picker_control 'RAbbitDenAppProof' 2 >/dev/null 2>&1; then
    if ! find_picker_control 'Documents' 2 >/dev/null 2>&1; then
      tap_picker 'Show roots'
      device=$(adb shell settings get global device_name | tr -d '\r')
      model=$(adb shell getprop ro.product.model | tr -d '\r')
      if [[ $device != null ]] && find_picker_control "$device" 2 >/dev/null 2>&1; then
        tap_picker "$device"
      else
        tap_picker "$model"
      fi
    fi
    tap_picker 'Documents'
  fi
}

inventory_identity() {
  # The app is stopped so the database and its WAL can be copied consistently.
  local database
  database=$(adb shell run-as "$package" find . -name library.sqlite3 | tr -d '\r')
  test -n "$database"
  adb exec-out run-as "$package" cat "$database" > workspace.sqlite3
  rm -f workspace.sqlite3-wal workspace.sqlite3-shm
  if adb shell run-as "$package" test -f "$database-wal"; then
    adb exec-out run-as "$package" cat "$database-wal" > workspace.sqlite3-wal
  fi
  python3 - <<'PYTHON'
import sqlite3
from pathlib import Path

expected_size = Path("fixture.txt").stat().st_size
with sqlite3.connect("file:workspace.sqlite3?mode=ro", uri=True) as db:
    roots = db.execute(
        "SELECT id, android_display_name, last_scanned_at FROM library_roots "
        "WHERE storage_kind = 'android_document_tree'"
    ).fetchall()
    assert len(roots) == 1 and roots[0][1] == "RAbbitDenAppProof" and roots[0][2], roots
    files = db.execute(
        "SELECT root_id, hex(document_id), display_name, declared_size FROM android_inventory_files"
    ).fetchall()
    assert len(files) == 1 and files[0][2:] == ("Evening.nes", expected_size), files
    assert files[0][0] == roots[0][0] and files[0][1], files
    print(files[0][0], files[0][1])
PYTHON
}

echo 'Stopping the background application while the system picker remains open'
open_fixture_picker
picker_pid=$(adb shell pidof "$package" | tr -d '\r')
test -n "$picker_pid"
# am kill stops a cached process while preserving its activity stack and result routing.
adb shell am kill "$package"
for attempt in {1..15}; do
  if ! adb shell pidof "$package"; then
    break
  fi
  sleep 0.5
done
if adb shell pidof "$package"; then
  echo 'The application process did not stop while the picker stayed open' >&2
  exit 1
fi
allow_fixture
# Android WebView may combine a file name and its reported size in one node.
find_control 'Evening.nes' 15 contains
recovered_pid=$(adb shell pidof "$package" | tr -d '\r')
test -n "$recovered_pid"
test "$recovered_pid" != "$picker_pid"
adb shell am force-stop "$package"
inventory_identity > recovered-identity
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
open_fixture_picker
allow_fixture
find_control 'Folder ready.'
find_control 'Evening.nes' 15 contains
adb shell am force-stop "$package"
inventory_identity > reconnected-identity
cmp recovered-identity reconnected-identity
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp fixture.txt -
echo 'The Android application handled picker cancellation, process recreation, restart, unavailable access, and reconnect with stable folder and file identity. The source bytes match.'
