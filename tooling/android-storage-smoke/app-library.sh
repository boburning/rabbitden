#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -Eeuo pipefail

: "${ANDROID_HOME:?Android SDK is required}"
: "${ANDROID_NDK_HOME:?Android NDK r28c is required}"
apk=$(realpath -e -- "${1:?Select the debug APK}")
driver_build=${2:+$(realpath -e -- "$2")}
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
if [[ -z $driver_build ]]; then
  build_control_driver
  driver_build="$scratch/android-build"
fi
adb install "$apk"
install_control_driver "$package" "$driver_build"
adb shell svc power stayon true
adb shell mkdir -p /sdcard/Documents/RAbbitDenAppProof/Reviewed /sdcard/Documents/LibraryBaseline/Existing /sdcard/Documents/RAbbitDenOutput/Exported
adb shell mkdir -p /sdcard/Documents/RAbbitDenWrong/OtherFiles
printf 'Previously saved folder fixture\n' > baseline.txt
adb push baseline.txt /sdcard/Documents/LibraryBaseline/Existing/Anchor.nes
printf 'Unchanged file in the destination\n' > keep.txt
adb push keep.txt /sdcard/Documents/RAbbitDenOutput/Keep.nes
python3 - <<'PYTHON'
from hashlib import md5, sha256
import json
from pathlib import Path

program = bytes(range(256)) * 64
cartridge = b"NES\x1a" + bytes([1]) + bytes(11) + program
Path("fixture.txt").write_bytes(cartridge)
Path("invalid-cartridge.nes").write_bytes(bytes(len(cartridge)))
ra_hash = md5(program, usedforsecurity=False).hexdigest()
Path("fixture-ra-hash").write_text(ra_hash)
Path("fixture-sha256").write_text(sha256(cartridge).hexdigest())

for name, auth in [("Supported.html", None), ("SignedIn.htm", {"user": {}})]:
    page = {
        "component": "game/[game]/hashes",
        "url": "/game/73/hashes",
        "props": {
            "auth": auth,
            "game": {"id": 73, "title": "Synthetic Android cartridge", "system": {"id": 7}},
            "hashes": [{"md5": ra_hash, "labels": []}],
        },
    }
    Path(name).write_text(
        '<!doctype html><html><head>'
        '<link rel="canonical" href="https://retroachievements.org/game/73/hashes">'
        '<meta name="description" content="View the 1 supported game hash registered for Synthetic Android cartridge achievements.">'
        '</head><body><script type="application/json" data-page="app">'
        + json.dumps(page)
        + '</script></body></html>',
        encoding="utf-8",
    )
PYTHON
expected_ra_hash=$(cat fixture-ra-hash)
expected_sha256=$(cat fixture-sha256)
adb push fixture.txt /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes
adb push Supported.html SignedIn.htm /sdcard/Documents/RAbbitDenAppProof/Reviewed/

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
  show_fixture "$@"
}

show_fixture() {
  local folder=${1:-RAbbitDenAppProof} child=${2:-Reviewed}
  if ! find_picker_control "$child" 2 >/dev/null 2>&1; then
    show_fixture_parent "$folder"
    tap_picker "$folder"
  fi
  find_picker_control 'Use this folder'
}

allow_fixture() {
  tap_picker 'Use this folder'
  tap_picker 'Allow'
}

show_fixture_parent() {
  if ! find_picker_control "$1" 2 >/dev/null 2>&1; then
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

snapshot_database() {
  # The app is stopped so the database and its WAL can be copied consistently.
  local database
  database=$(adb shell run-as "$package" find . -name library.sqlite3 | tr -d '\r')
  test -n "$database"
  adb exec-out run-as "$package" cat "$database" > workspace.sqlite3
  rm -f workspace.sqlite3-wal workspace.sqlite3-shm
  if adb shell run-as "$package" test -f "$database-wal"; then
    adb exec-out run-as "$package" cat "$database-wal" > workspace.sqlite3-wal
  fi
}

inventory_identity() {
  local expected_reconnect=${1:-false}
  snapshot_database
  python3 - "$expected_reconnect" <<'PYTHON'
import sqlite3
import sys
from pathlib import Path

expected_size = Path("fixture.txt").stat().st_size
with sqlite3.connect("file:workspace.sqlite3?mode=ro", uri=True) as db:
    roots = db.execute(
        "SELECT id, android_display_name, last_scanned_at FROM library_roots "
        "WHERE storage_kind = 'android_document_tree' ORDER BY android_display_name"
    ).fetchall()
    assert [root[1] for root in roots] == ["LibraryBaseline", "RAbbitDenAppProof"], roots
    assert all(root[2] for root in roots), roots
    files = db.execute(
        "SELECT root_id, hex(document_id), display_name, declared_size "
        "FROM android_inventory_files ORDER BY display_name"
    ).fetchall()
    expected_names = ["Anchor.nes", "Evening.nes", "SignedIn.htm", "Supported.html"]
    if sys.argv[1] == "true":
        expected_names.insert(2, "Returned.nes")
    assert [file[2] for file in files] == expected_names, files
    assert files[1][3] == expected_size, files
    for root_id, document_id, name, size in files[-2:]:
        assert root_id == roots[1][0] and document_id and size == Path(name).stat().st_size
    if sys.argv[1] == "true":
        root_id, document_id, _, size = files[2]
        assert root_id == roots[1][0] and document_id, files
        assert size == Path("returned.txt").stat().st_size, files

    # Compare the identities of the two original documents across reconnection.
    for root, file in zip(roots, files[:2]):
        assert root[0] == file[0] and file[1], (root, file)
        print(file[0], file[1])
PYTHON
}

echo 'Saving an existing folder before the process recreation scenario'
open_fixture_picker 'LibraryBaseline' 'Existing'
allow_fixture
find_control 'File check for Anchor.nes'

echo 'Stopping the background application while the system picker remains open'
picker_pid=$(adb shell pidof "$package" | tr -d '\r')
test -n "$picker_pid"
instrument_control stopProductionPickerCaller 'Add folder'
show_fixture
if adb shell pidof "$package"; then
  echo 'The application unexpectedly restarted before the picker returned a folder' >&2
  exit 1
fi
allow_fixture
# The exact file action identifies this row even when Android combines its other labels.
find_control 'File check for Evening.nes'
recovered_pid=$(adb shell pidof "$package" | tr -d '\r')
test -n "$recovered_pid"
test "$recovered_pid" != "$picker_pid"
echo 'Checking the actual retained NES cartridge through the Rust reader'
tap 'File check for Evening.nes'
find_control 'No saved file check' 15 contains
tap 'Check file'
find_control 'File check saved.' 20 contains
find_control 'No match in imported public listings' 15 contains
find_control "$expected_ra_hash" 15 contains
find_control "$expected_sha256" 15 contains
adb shell am force-stop "$package"
inventory_identity > recovered-identity
python3 - "$expected_ra_hash" "$expected_sha256" <<'PYTHON'
import sqlite3
import sys
from pathlib import Path

with sqlite3.connect("file:workspace.sqlite3?mode=ro", uri=True) as db:
    hash_rows = db.execute(
        "SELECT observed.ra_hash, observed.file_sha256, doc.sha256, observed.observed_at "
        "FROM ra_provider_hash_observations observed "
        "JOIN provider_document_observations doc USING (copy_id)"
    ).fetchall()
ra_hash, fingerprint = sys.argv[1:]
assert len(hash_rows) == 1 and hash_rows[0][:3] == (ra_hash, fingerprint, fingerprint), hash_rows
Path("checked-at").write_text(hash_rows[0][3])
PYTHON
echo 'Verifying the retained folder and saved cartridge check after restart'
start
find_control 'File check for Evening.nes'
tap 'File check for Evening.nes'
find_control "$expected_ra_hash" 15 contains
tap 'Close file check'
echo 'Importing the saved listing through the actual retained HTML descriptor'
tap 'Import hashes for Supported.html'
set_control_text 'Capture date and time (UTC)' '2026-01-01 14:30'
tap 'Import saved page'
find_control 'Imported supported hashes for RA game 73.' 20 contains
tap 'Import saved page'
find_control 'Supported hashes for RA game 73 are already saved.' 20 contains
tap 'Close hash import'
tap 'Import hashes for SignedIn.htm'
set_control_text 'Capture date and time (UTC)' '2026-01-02 14:30'
tap 'Import saved page'
find_control 'Save the Supported Game Hashes page while signed out' 20 contains
tap 'Close hash import'
tap 'File check for Evening.nes'
find_control 'Listed as compatible' 15 contains
find_control 'Synthetic Android cartridge' 15 contains
find_control "$expected_ra_hash" 15 contains
echo 'Canceling the writable output folder picker'
tap 'Save separate copy'
find_picker_control 'Use this folder'
cancel_folder_picker 'Save separate copy'
test -z "$(adb shell "find /sdcard/Documents/RAbbitDenOutput -maxdepth 1 -name 'RAbbitDen-*.nes'" | tr -d '\r')"

choose_output_folder() {
  tap 'Save separate copy'
  show_fixture 'RAbbitDenOutput' 'Exported'
  allow_fixture
}

adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp fixture.txt -
echo 'Changing the source while the output folder picker is open'
tap 'Save separate copy'
show_fixture 'RAbbitDenOutput' 'Exported'
adb push invalid-cartridge.nes /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes
allow_fixture
find_control 'The cartridge changed. Check the file again before saving a copy.' 20 contains
test -z "$(adb shell "find /sdcard/Documents/RAbbitDenOutput -maxdepth 1 -name 'RAbbitDen-*.nes'" | tr -d '\r')"
tap 'Check file'
find_control 'complete NES/Famicom cartridge' 20 contains
find_control "$expected_ra_hash" 15 contains
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp invalid-cartridge.nes -
adb push fixture.txt /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes
echo 'Saving a separate verified NES copy in the selected output folder'
choose_output_folder
find_control 'Saved verified copy RAbbitDen-' 20 contains
exported_path=$(adb shell "find /sdcard/Documents/RAbbitDenOutput -maxdepth 1 -name 'RAbbitDen-*.nes'" | tr -d '\r')
[[ $exported_path =~ ^/sdcard/Documents/RAbbitDenOutput/RAbbitDen-[a-f0-9]{8}\.nes$ ]]
adb exec-out cat "$exported_path" | cmp fixture.txt -
adb exec-out cat /sdcard/Documents/RAbbitDenOutput/Keep.nes | cmp keep.txt -
assert_read_grant() {
  local folder=${1:-RAbbitDenAppProof} expected=${2:-true}
  adb shell dumpsys activity permissions | python3 -c '
import re
import sys
from urllib.parse import unquote

package, folder, expected = sys.argv[1:]
tree = f"content://com.android.externalstorage.documents/tree/primary:Documents/{folder}"
has_read = False
for grant in re.split(r"(?m)^\s*UriPermission\{", sys.stdin.read())[1:]:
    uri = unquote(grant.splitlines()[0].split()[1])
    target = re.search(r"\btargetPkg=(\S+)", grant)
    persisted = re.search(r"\bpersisted=0x([0-9a-f]+)", grant)
    if uri == tree and target and target[1] == package and persisted and int(persisted[1], 16) & 1:
        has_read = True
        break
if has_read != (expected == "true"):
    sys.exit(f"Unexpected persisted read grant for {folder}: {has_read}")
' "$package" "$folder" "$expected"
}
assert_read_grant
adb shell am force-stop "$package"
adb shell mv /sdcard/Documents/RAbbitDenAppProof /sdcard/Documents/RAbbitDenAppMoved
echo 'Checking saved metadata while the source folder is unavailable'
start
find_control 'File check for Evening.nes'
find_control 'Folder access unavailable.' 15 contains
tap 'File check for Evening.nes'
find_control "$expected_ra_hash" 15 contains
find_control 'Listed as compatible' 15 contains
tap 'Close file check'
echo 'Canceling reconnect and refusing a different Android folder'
tap 'Reconnect folder'
find_picker_control 'Use this folder'
cancel_folder_picker 'Reconnect folder'
find_control 'File check for Evening.nes'
assert_read_grant RAbbitDenWrong false
tap 'Reconnect folder'
show_fixture 'RAbbitDenWrong' 'OtherFiles'
allow_fixture
find_control 'Choose the original folder to restore access.'
tap 'OK'
find_control 'Folder access unavailable.' 15 contains
find_control 'File check for Evening.nes'
assert_read_grant RAbbitDenWrong false
adb shell mv /sdcard/Documents/RAbbitDenAppMoved /sdcard/Documents/RAbbitDenAppProof
printf 'New metadata fixture after reconnect\n' > returned.txt
adb push returned.txt /sdcard/Documents/RAbbitDenAppProof/Reviewed/Returned.nes
tap 'Reconnect folder'
show_fixture
allow_fixture
find_control 'Folder reconnected.'
assert_read_grant
find_control 'File check for Returned.nes'
find_control 'File check for Evening.nes'
adb shell am force-stop "$package"
inventory_identity true > reconnected-identity
cmp recovered-identity reconnected-identity
python3 - "$expected_ra_hash" <<'PYTHON'
import sqlite3
import sys
from pathlib import Path

with sqlite3.connect("file:workspace.sqlite3?mode=ro", uri=True) as db:
    capture = db.execute(
        "SELECT c.page_game_id, c.captured_at, h.ra_hash "
        "FROM ra_catalog_captures c JOIN ra_catalog_hashes h USING (system_id, page_game_id)"
    ).fetchall()
    checked = db.execute("SELECT observed_at FROM ra_provider_hash_observations").fetchall()
assert capture == [(73, "2026-01-01T14:30:00.000000000Z", sys.argv[1])], capture
assert checked == [(Path("checked-at").read_text(),)], checked
PYTHON
assert_read_grant
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp fixture.txt -
adb exec-out cat /sdcard/Documents/LibraryBaseline/Existing/Anchor.nes | cmp baseline.txt -
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Returned.nes | cmp returned.txt -
for name in Supported.html SignedIn.htm; do
  adb exec-out cat "/sdcard/Documents/RAbbitDenAppProof/Reviewed/$name" | cmp "$name" -
done
echo 'Adding the output folder and checking the actual exported cartridge after app restart'
start
open_fixture_picker 'RAbbitDenOutput' 'Exported'
allow_fixture
exported_name=${exported_path##*/}
tap "File check for $exported_name"
find_control 'No saved file check' 15 contains
tap 'Check file'
find_control 'File check saved.' 20 contains
find_control 'Listed as compatible' 15 contains
find_control "$expected_ra_hash" 15 contains
find_control "$expected_sha256" 15 contains
adb exec-out cat "$exported_path" | cmp fixture.txt -
adb exec-out cat /sdcard/Documents/RAbbitDenOutput/Keep.nes | cmp keep.txt -
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp fixture.txt -
echo 'The Android application retained the saved listing, refused signed-in HTML and changed cartridge bytes, and exported a separate NES copy. It reopened and verified the exported copy after restart. Original files match.'

output_observation() {
  snapshot_database
  python3 - "$exported_name" "$1" <<'PYTHON'
import sqlite3
import sys

with sqlite3.connect("file:workspace.sqlite3?mode=ro", uri=True) as db:
    rows = db.execute(
        "SELECT r.id, d.copy_id, d.sha256, h.file_sha256 "
        "FROM library_roots r JOIN android_inventory_files i ON i.root_id = r.id "
        "JOIN provider_document_observations d USING (root_id, document_id) "
        "JOIN ra_provider_hash_observations h USING (copy_id) "
        "WHERE r.android_display_name = 'RAbbitDenOutput' AND i.display_name = ?",
        (sys.argv[1],),
    ).fetchall()
assert len(rows) == 1 and rows[0][2:] == (sys.argv[2], sys.argv[2]), rows
print(*rows[0][:2])
PYTHON
}

adb shell am force-stop "$package"
output_observation "$expected_sha256" > exported-identity
start
find_control "File check for $exported_name"
find_control 'Rescan folder'
python3 - <<'PYTHON'
from hashlib import sha256
from pathlib import Path

revised = bytearray(Path("fixture.txt").read_bytes())
revised[-1] ^= 1
Path("revised.nes").write_bytes(revised)
Path("revised-sha256").write_text(sha256(revised).hexdigest())
PYTHON
revised_sha256=$(cat revised-sha256)
adb push returned.txt /sdcard/Documents/RAbbitDenOutput/Rescan-item.nes
adb push revised.nes "$exported_path"
echo 'Rescanning the selected retained Android folder without a picker'
tap 'Rescan folder'
find_control 'Folder rescanned.'
find_control 'File check for Rescan-item.nes'
tap "File check for $exported_name"
find_control "$expected_sha256" 15 contains
tap 'Check file'
find_control 'File check saved.' 20 contains
find_control "$revised_sha256" 15 contains
find_control 'No match in imported public listings' 15 contains
adb shell am force-stop "$package"
output_observation "$revised_sha256" > rescanned-identity
cmp exported-identity rescanned-identity
start
find_control 'File check for Rescan-item.nes'
tap "File check for $exported_name"
find_control "$revised_sha256" 15 contains
tap 'Close file check'
find_control 'Rescan folder'
adb shell mv /sdcard/Documents/RAbbitDenOutput /sdcard/Documents/RAbbitDenOutputMoved
tap 'Rescan folder'
find_control 'Could not list the Android folder. Check access and choose it again.'
tap 'OK'
find_control 'Folder access unavailable.' 15 contains
find_control 'File check for Rescan-item.nes'
adb shell mv /sdcard/Documents/RAbbitDenOutputMoved /sdcard/Documents/RAbbitDenOutput
adb exec-out cat /sdcard/Documents/RAbbitDenOutput/Rescan-item.nes | cmp returned.txt -
adb exec-out cat "$exported_path" | cmp revised.nes -
adb exec-out cat /sdcard/Documents/RAbbitDenOutput/Keep.nes | cmp keep.txt -
adb exec-out cat /sdcard/Documents/RAbbitDenAppProof/Reviewed/Evening.nes | cmp fixture.txt -
echo 'The Android application rescanned a retained folder without another picker, detected the new document, and kept existing folder and copy IDs. An explicit file check verified the same-size replacement. Restart and an unavailable-folder rescan preserved the last inventory.'

echo 'Checking a retained PSP homebrew package in the Android Library'
python3 - <<'PYTHON'
from hashlib import sha256
from pathlib import Path
from struct import pack_into

package = bytearray(92)
package[:4] = b"\0PBP"
pack_into("<8I", package, 8, *(40,) * 7, len(package))
package[40:47] = b"\x7fELF\x01\x01\x01"
package[58:64] = b"\x08\0\x01\0\0\0"
pack_into("<H", package, 80, 52)
Path("Homebrew.PBP").write_bytes(package)
Path("homebrew-sha256").write_text(sha256(package).hexdigest())
Path("changed.pbp").write_bytes(package + b"\0")
replacement = bytearray(package)
replacement[51] = 1
Path("same-size.pbp").write_bytes(replacement)
package[40:44] = b"~PSP"
Path("Unsupported.pbp").write_bytes(package)
PYTHON
psp_folder=/sdcard/Documents/RAbbitDenPspProof/Packages
psp_digest=$(cat homebrew-sha256)
adb shell mkdir -p "$psp_folder"
adb push Homebrew.PBP Unsupported.pbp "$psp_folder/"
open_fixture_picker RAbbitDenPspProof Packages
allow_fixture
find_control 'PSP package check for Unsupported.pbp'
tap 'PSP package check for Unsupported.pbp'
tap 'Check PSP package'
find_control 'Choose a PBP with a PSP ELF32 executable and an empty data archive.' 20 contains
tap 'Close package check'

check_psp_package() {
  tap 'PSP package check for Homebrew.PBP'
  tap 'Check PSP package'
  find_control 'PSP homebrew package verified.' 20 contains
  find_control "$psp_digest" 15 contains
}

psp_observation() {
  snapshot_database
  python3 - "$psp_digest" <<'PYTHON'
import sqlite3
import sys

with sqlite3.connect("file:workspace.sqlite3?mode=ro", uri=True) as db:
    rows = db.execute(
        "SELECT i.display_name, d.root_id, d.copy_id, d.sha256, d.size_bytes "
        "FROM android_inventory_files i "
        "JOIN provider_document_observations d USING (root_id, document_id) "
        "WHERE i.display_name IN ('Homebrew.PBP', 'Unsupported.pbp')"
    ).fetchall()
assert len(rows) == 1 and rows[0][0] == 'Homebrew.PBP' and rows[0][3:] == (sys.argv[1], 92), rows
print(*rows[0][1:3])
PYTHON
}

check_psp_package
psp_output=/sdcard/Documents/RAbbitDenPspOutput
adb shell mkdir -p "$psp_output/PspExported"
adb push Unsupported.pbp "$psp_output/Keep.pbp"
find_psp_output() {
  adb shell "find $psp_output -maxdepth 1 -name 'RAbbitDen-*.pbp'" | tr -d '\r'
}

echo 'Canceling the PSP output picker without creating a document'
tap 'Save separate PSP copy'
find_picker_control 'Use this folder'
cancel_folder_picker 'Save separate PSP copy'
test -z "$(find_psp_output)"

echo 'Refusing a same-size PSP change while the output picker is open'
tap 'Save separate PSP copy'
show_fixture 'RAbbitDenPspOutput' 'PspExported'
adb push same-size.pbp "$psp_folder/Homebrew.PBP"
allow_fixture
find_control 'The package changed. Check the PSP package again before saving.' 20 contains
test -z "$(find_psp_output)"
adb exec-out cat "$psp_folder/Homebrew.PBP" | cmp same-size.pbp -
adb push Homebrew.PBP "$psp_folder/Homebrew.PBP"
tap 'Check PSP package'
find_control 'PSP homebrew package verified.' 20 contains

echo 'Saving a separate exact PSP package in the selected output folder'
tap 'Save separate PSP copy'
show_fixture 'RAbbitDenPspOutput' 'PspExported'
allow_fixture
find_control 'Saved verified copy RAbbitDen-' 20 contains
psp_exported_path=$(find_psp_output)
[[ $psp_exported_path =~ ^/sdcard/Documents/RAbbitDenPspOutput/RAbbitDen-[a-f0-9]{8}\.pbp$ ]]
adb exec-out cat "$psp_exported_path" | cmp Homebrew.PBP -
adb exec-out cat "$psp_output/Keep.pbp" | cmp Unsupported.pbp -

adb push changed.pbp "$psp_folder/Homebrew.PBP"
tap 'Check PSP package'
find_control 'File or folder changed. Rescan its folder before checking again.' 20 contains
adb push Homebrew.PBP "$psp_folder/Homebrew.PBP"
adb shell am force-stop "$package"
psp_observation > psp-checked-identity
start
find_control 'PSP package check for Homebrew.PBP'
check_psp_package
tap 'Open in PPSSPP'
find_control 'Install the official PPSSPP 1.20.4 Android APK to open this package.' 20 contains
adb shell am force-stop "$package"
psp_observation > psp-reopened-identity
cmp psp-checked-identity psp-reopened-identity
adb exec-out cat "$psp_folder/Homebrew.PBP" | cmp Homebrew.PBP -
adb exec-out cat "$psp_folder/Unsupported.pbp" | cmp Unsupported.pbp -
adb exec-out cat "$psp_exported_path" | cmp Homebrew.PBP -
echo 'The Android Library verified the retained PSP package, refused changed input, and kept its saved fingerprint and identity after restart. It published one separately verified PSP copy and kept the source files and existing destination document.'

verify_production_ppsspp_handoff() (
  source "$source_dir/ppsspp-fixture.sh"
  local games=/sdcard/Documents/RAbbitDenPspHandoff/Games
  local path="$games/EBOOT.PBP"
  local log_pid emulator_pid observed_boot= attempt stage expected_uri app_pid
  install_ppsspp_fixture
  adb shell mkdir -p "$games"
  adb push EBOOT.PBP "$path"
  start
  open_fixture_picker 'RAbbitDenPspHandoff' 'Games'
  allow_fixture
  tap 'PSP package check for EBOOT.PBP'
  tap 'Check PSP package'
  find_control "$ppsspp_fixture_pbp_sha256" 20 contains

  python3 - <<'PYTHON'
from pathlib import Path

package = bytearray(Path("EBOOT.PBP").read_bytes())
package[-1] ^= 1
Path("changed-handoff.pbp").write_bytes(package)
PYTHON
  adb push changed-handoff.pbp "$path"
  tap 'Open in PPSSPP'
  find_control 'The package changed. Check the PSP package again before opening it.' 30 contains
  if adb shell pidof "$ppsspp_fixture_package"; then
    echo 'PPSSPP opened after a same-size change to the selected package' >&2
    return 1
  fi
  test -z "$(adb shell run-as "$package" find cache/ppsspp-handoff -name '*.pbp' | tr -d '\r')"
  adb push EBOOT.PBP "$path"
  tap 'Check PSP package'
  find_control "$ppsspp_fixture_pbp_sha256" 20 contains

  app_pid=$(adb shell pidof "$package" | tr -d '\r')
  adb logcat -T 1 -v brief 'PPSSPP:V' 'PpssppActivity:V' 'AndroidRuntime:E' '*:S' > production-ppsspp.log &
  log_pid=$!
  trap 'kill "$log_pid" 2>/dev/null || true; wait "$log_pid" 2>/dev/null || true' EXIT
  tap 'Open in PPSSPP'
  for attempt in {1..45}; do
    emulator_pid=$(adb shell pidof "$ppsspp_fixture_package" 2>/dev/null | tr -d '\r') || true
    stage=$(adb shell run-as "$package" find cache/ppsspp-handoff -name '*.pbp' | tr -d '\r')
    if [[ $emulator_pid =~ ^[0-9]+$ && $stage =~ ^cache/ppsspp-handoff/[a-f0-9]{32}\.pbp$ ]]; then
      expected_uri="content://$package.ppsspp/document/$(basename "${stage%.pbp}")%3AEBOOT%2EPBP"
      if observed_boot=$(grep -E "\\([[:space:]]*$emulator_pid\\):" production-ppsspp.log |
          grep -F "Booted $expected_uri..."); then
        break
      fi
    fi
    sleep 1
  done
  if [[ -z $observed_boot ]]; then
    if [[ $stage =~ ^cache/ppsspp-handoff/[a-f0-9]{32}\.pbp$ ]] &&
        adb exec-out run-as "$package" cat "$stage" | cmp EBOOT.PBP -; then
      echo 'The verified private staged document still matches the pinned package.'
    fi
    tail -60 production-ppsspp.log >&2
    echo 'PPSSPP did not report booting the production staged package' >&2
    return 1
  fi
  printf '%s\n' "$observed_boot"
  adb shell dumpsys activity activities | grep 'topResumedActivity' | grep -F "$ppsspp_fixture_package/"
  adb exec-out run-as "$package" cat "$stage" | cmp EBOOT.PBP -
  adb shell input keyevent KEYCODE_HOME
  adb shell am start -W --activity-reorder-to-front --activity-single-top -n "$package/.MainActivity"
  test "$(adb shell pidof "$package" | tr -d '\r')" = "$app_pid"
  find_control 'Sent the verified package to PPSSPP.'
  adb exec-out cat "$path" | cmp EBOOT.PBP -
  adb shell am force-stop "$ppsspp_fixture_package"
  echo 'The production Android Library refused a changed source and handed a separately staged exact PBP to the pinned PPSSPP build. PPSSPP booted it and returning to Library preserved the original.'
)

if [[ ${RABBITDEN_LIBRARY_PPSSPP:-false} == true ]]; then
  verify_production_ppsspp_handoff
fi
