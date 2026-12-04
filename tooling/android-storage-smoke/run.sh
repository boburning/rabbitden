#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

: "${ANDROID_HOME:?Android SDK is required}"
: "${ANDROID_NDK_HOME:?Android NDK r28c is required}"
if ! command -v 7z >/dev/null; then
  echo '7-Zip (7z) is required to generate the compressed fixture' >&2
  exit 1
fi
sdk_bin="$ANDROID_HOME/build-tools/35.0.1"
android_jar="$ANDROID_HOME/platforms/android-35/android.jar"
ndk_bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
android_clang="$ndk_bin/x86_64-linux-android35-clang"
native_entry=lib/x86_64/librabbitden_storage_smoke.so
fixture_package=io.github.boburning.rabbitden.storagesmoke
fixture_directory=/sdcard/Documents/RabbitDenFeasibility
fixture_document="$fixture_directory/Reviewed/fixture.txt"
output_directory=/sdcard/Documents/RabbitDenOutputFeasibility
source_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cd "$scratch"
test "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" = 1
test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
adb shell getprop ro.build.fingerprint
adb shell svc power stayon true
adb shell settings put system screen_off_timeout 1800000

# Build the native reader and package the fixture outside the checkout.
(
  cd "$source_dir"
  CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$android_clang" \
    CC_x86_64_linux_android="$android_clang" AR_x86_64_linux_android="$ndk_bin/llvm-ar" \
    SQLX_OFFLINE=true cargo build --locked --release --target x86_64-linux-android \
    --manifest-path native/Cargo.toml --target-dir "$scratch/target"
)
# Build the fixture Activity from the runner's Kotlin compiler and SDK tools.
kotlinc -version
kotlinc "$source_dir/StorageSmokeActivity.kt" "$source_dir/ProviderInventoryCursor.kt" \
  -jvm-target 17 -include-runtime -no-reflect \
  -classpath "$android_jar" -d smoke.jar
# The SDK 35 D8 cannot read the hosted Kotlin 2.4 metadata.
curl --fail --silent --show-error --location --output r8.jar \
  https://dl.google.com/dl/android/maven2/com/android/tools/r8/9.5.34/r8-9.5.34.jar
echo '4707833a0187bc2715a0f7da0193954a27e411bfdf2f4ebdd320d35fdb630a35  r8.jar' | sha256sum --check
java -cp r8.jar com.android.tools.r8.D8 --lib "$android_jar" --min-api 35 --output . smoke.jar
"$sdk_bin/aapt" package -f -M "$source_dir/AndroidManifest.xml" -I "$android_jar" -F unsigned.apk
"$sdk_bin/aapt" add unsigned.apk classes.dex
python3 - "$native_entry" <<'PY'
import sys
import zipfile

entry = sys.argv[1]
with zipfile.ZipFile("unsigned.apk", "a", compression=zipfile.ZIP_STORED) as apk:
    apk.write("target/x86_64-linux-android/release/librabbitden_storage_smoke.so", entry)
PY
"$sdk_bin/zipalign" -f -P 16 4 unsigned.apk aligned.apk
RABBITDEN_SMOKE_KEY_PASSWORD=$(openssl rand -hex 16)
export RABBITDEN_SMOKE_KEY_PASSWORD
keytool -genkeypair -noprompt -keystore smoke.jks -storepass:env RABBITDEN_SMOKE_KEY_PASSWORD \
  -alias smoke -keyalg RSA -dname 'CN=RAbbitDen storage smoke' -validity 1
"$sdk_bin/apksigner" sign --ks smoke.jks --ks-pass env:RABBITDEN_SMOKE_KEY_PASSWORD \
  --out smoke.apk aligned.apk
unset RABBITDEN_SMOKE_KEY_PASSWORD
"$sdk_bin/zipalign" -c -P 16 -v 4 smoke.apk
unzip -p smoke.apk "$native_entry" > packaged-reader.so
cmp packaged-reader.so target/x86_64-linux-android/release/librabbitden_storage_smoke.so
"$ndk_bin/llvm-readelf" -lW packaged-reader.so | python3 -c '
import sys

loads = [line.split() for line in sys.stdin if line.strip().startswith("LOAD ")]
if not loads or any(int(segment[-1], 0) < 16384 for segment in loads):
    sys.exit("The packaged Rust library does not have 16 KB ELF alignment")
print("Packaged Rust library has 16 KB ELF alignment")
'
adb install smoke.apk
adb shell mkdir -p "$fixture_directory/Reviewed" "$output_directory"
python3 - <<'PY'
from pathlib import Path

program = bytes(range(256)) * 768
header = bytearray(16)
header[:4] = b"NES\x1a"
header[4] = len(program) // 16384
Path("fixture.txt").write_bytes(header + program)
PY
fixture_digest=$(sha256sum fixture.txt | cut -d' ' -f1)
fixture_size=$(wc -c < fixture.txt)
fixture_ra_hash=$(tail -c +17 fixture.txt | md5sum | cut -d' ' -f1)
fixture_system=7
fixture_page_game=0
previous_nes_observation="$scratch/previous-nes.json"
fixture_fingerprint="$fixture_size $fixture_digest"
fixture_status="Read through Rust: $fixture_fingerprint"
adb push fixture.txt "$fixture_document"
printf 'A different document with the same display name.' > shadow.txt
adb push shadow.txt "$fixture_directory/fixture.txt"
: > existing.txt
adb push existing.txt "$output_directory/rabbitden-verified-copy.txt"
list_output() {
  adb exec-out find "$output_directory" -maxdepth 1 -type f -print0 | LC_ALL=C sort -z
}
list_output > before-copy
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard

start() {
  adb shell am start -W -n "$fixture_package/.StorageSmokeActivity" \
    --ei ra-system-id "$fixture_system" --ei ra-page-game-id "$fixture_page_game" \
    --ez ppsspp-handoff "${handoff_mode:-false}"
}

stop() {
  adb shell am force-stop "$fixture_package"
  if adb shell pidof "$fixture_package"; then
    echo 'The fixture process is still running after force-stop' >&2
    return 1
  fi
}

restart() {
  stop
  start
  adb shell pidof "$fixture_package"
}

# Read a stopped fixture's private SQLite workspace without logging its locator.
observed_identities() {
  local capture
  capture=$(mktemp -d "$scratch/root-snapshot.XXXXXX")
  adb exec-out run-as "$fixture_package" cat databases/storage-smoke.sqlite3 > "$capture/registry.sqlite3"
  if adb shell run-as "$fixture_package" test -f databases/storage-smoke.sqlite3-wal; then
    adb exec-out run-as "$fixture_package" cat databases/storage-smoke.sqlite3-wal > "$capture/registry.sqlite3-wal"
  fi
  adb exec-out run-as "$fixture_package" cat files/ra-check.json > "$capture/ra-check.json"
  python3 - "$capture/registry.sqlite3" "$fixture_size" "$fixture_digest" "$capture/ra-check.json" "$fixture_ra_hash" "$fixture_system" "$previous_nes_observation" <<'PY'
import json
import re
import sqlite3
import sys
from pathlib import Path

with sqlite3.connect(sys.argv[1]) as store:
    rows = store.execute(
        "SELECT id, locator, last_scanned_at FROM library_roots WHERE storage_kind = 'android_document_tree'"
    ).fetchall()
    inventory = store.execute(
        "SELECT root_id, document_id, display_name, declared_size FROM android_inventory_files"
    ).fetchall()
    observations = store.execute(
        "SELECT root_id, document_id, copy_id, size_bytes, sha256 FROM provider_document_observations"
    ).fetchall()
    hashes = store.execute(
        "SELECT copy_id, system_id, file_sha256, ra_hash, engine_version, observed_at, "
        "reader_version, validator_version "
        "FROM ra_provider_hash_observations"
    ).fetchall()
if len(rows) != 1 or not re.fullmatch(r"[a-f0-9]{32}", rows[0][0]):
    sys.exit("Expected one core-owned provider root ID")
expected = {
    "authority": "com.android.externalstorage.documents",
    "document_id": list(map(ord, "primary:Documents/RabbitDenFeasibility")),
}
if json.loads(rows[0][1]) != expected:
    sys.exit("Expected the provider's tree identity without a platform grant")
expected_document = "primary:Documents/RabbitDenFeasibility/Reviewed/fixture.txt"
shadow_document = "primary:Documents/RabbitDenFeasibility/fixture.txt"
expected_listing = {
    (rows[0][0], expected_document.encode("utf-16le"), "fixture.txt", int(sys.argv[2])),
    (rows[0][0], shadow_document.encode("utf-16le"), "fixture.txt",
     len(b"A different document with the same display name.")),
}
if rows[0][2] is None or set(inventory) != expected_listing:
    sys.exit("The published listing must retain both same-name documents and their reported sizes")
if len(observations) != 1:
    sys.exit("Expected one byte observation for the selected nested provider document")
root, document, copy, size, digest = observations[0]
if (root, document, size, digest) != (rows[0][0], expected_document.encode("utf-16le"), int(sys.argv[2]), sys.argv[3]):
    sys.exit("The observation differs from the selected provider document")
if not re.fullmatch(r"[a-f0-9]{32}", copy) or copy == root:
    sys.exit("Expected an independent logical copy ID")
system = int(sys.argv[6])
check = json.loads(Path(sys.argv[4]).read_bytes())
expected_result = {
    "state": "computed",
    "raHash": sys.argv[5],
    "fileSha256": digest,
    "engineVersion": "12.5.0",
    "readerVersion": "2",
    "validatorVersion": "2",
}
expected_probe = {"copyId": copy, "systemId": system, "result": expected_result}
if not isinstance(check, dict) or check.get("probe") != expected_probe:
    sys.exit("Smoke check did not match the selected copy and independent cartridge hash")
current = [row for row in hashes if row[1] == system]
if (
    len(current) != 1
    or current[0][:5] != (copy, system, digest, sys.argv[5], "12.5.0")
    or current[0][6:] != ("2", "2")
):
    sys.exit("The workspace did not retain the checked provider hash and reader provenance")
previous = [row for row in hashes if row[1] != system]
previous_nes = Path(sys.argv[7])
if system == 7:
    if previous:
        sys.exit("Unexpected provider observations from other systems")
elif [list(row) for row in previous] != [json.loads(previous_nes.read_text())]:
    sys.exit("The Game Boy Advance check changed the previous NES observation")
expected_identity = {
    "state": "unknown",
    "copyId": copy,
    "systemId": system,
    "observation": {
        "raHash": sys.argv[5],
        "fileSha256": digest,
        "engineVersion": "12.5.0",
        "readerVersion": "2",
        "validatorVersion": "2",
        "observedAt": current[0][5],
    },
}
if check.get("identity") != expected_identity:
    sys.exit("The Android check did not interpret the persisted hash against its local catalog")
if system == 7:
    previous_nes.write_text(json.dumps(current[0]))
print(root, copy)
PY
}

# Poll the real accessibility tree and return the center of a visible node.
find_control() {
  local label=$1
  local max_attempts=${2:-15}
  for ((attempt=1; attempt<=max_attempts; attempt++)); do
    if adb shell rm -f /sdcard/rabbitden-smoke-ui.xml &&
        adb shell uiautomator dump /sdcard/rabbitden-smoke-ui.xml >/dev/null &&
        adb shell test -s /sdcard/rabbitden-smoke-ui.xml &&
        adb exec-out cat /sdcard/rabbitden-smoke-ui.xml > ui.xml &&
        python3 - "$label" <<'PY'
import re
import sys
import xml.etree.ElementTree as ET

label = sys.argv[1].casefold()
try:
    root = ET.parse("ui.xml").getroot()
except ET.ParseError:
    sys.exit(1)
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
  adb shell dumpsys window | sed -n '/mCurrentFocus=/p' >&2
  return 1
}

tap() {
  local location x y
  location=$(find_control "$1")
  read -r x y <<< "$location"
  adb shell input tap "$x" "$y"
}

cancel_folder_picker() {
  local label=$1
  local picker_component picker_package focus retry
  picker_component=$(adb shell cmd package resolve-activity --brief -a android.intent.action.OPEN_DOCUMENT_TREE | tr -d '\r' | tail -n 1)
  if [[ $picker_component != */* ]]; then
    echo 'Could not resolve the Android folder picker' >&2
    return 1
  fi
  picker_package=${picker_component%%/*}
  for retry in {1..5}; do
    focus=$(adb shell dumpsys window | sed -n '/mCurrentFocus=/p')
    # Back can navigate up inside the picker. Once it returns to the fixture,
    # wait for the cancellation state without pressing Back in the fixture.
    if [[ $focus == *" $picker_package/"* ]]; then
      adb shell input keyevent KEYCODE_BACK
    fi
    if find_control "$label" 2 >/dev/null 2>&1; then
      return 0
    fi
  done
  find_control "$label"
}

start
find_control 'No selected folder'
adb shell input keyevent KEYCODE_ENTER
find_control 'Use this folder'
cancel_folder_picker 'Picker canceled'
restart
find_control 'No selected folder'
echo 'Android keyboard opened and canceled the picker without persisting a grant'

tap 'Choose folder'
tap 'Use this folder'
tap 'Allow'
find_control "$fixture_status"
stop
registered_observation=$(observed_identities)
adb shell run-as "$fixture_package" rm files/ra-check.json
start
find_control "$fixture_status"
stop
test "$(observed_identities)" = "$registered_observation"
start
find_control "$fixture_status"
echo 'Rust verified the official NES hash of the nested provider document before and after process restart'

tap 'Save a copy'
find_control 'Use this folder'
cancel_folder_picker 'Copy picker canceled'
list_output > canceled-copy
cmp before-copy canceled-copy

# A changed synthetic input must fail before the provider creates a document.
tap 'Save a copy'
find_control 'Use this folder'
cp fixture.txt oversized.txt
printf x >> oversized.txt
adb push oversized.txt "$fixture_document"
tap 'Use this folder'
tap 'Allow'
find_control 'Copy could not be verified. Check the destination.'
list_output > changed-source-copy
cmp before-copy changed-source-copy
adb push fixture.txt "$fixture_document"
restart
find_control "$fixture_status"
echo 'Android refused to create output when the fixture exceeded its reviewed size'

tap 'Save a copy'
find_control 'Use this folder'
copy_picker_pid=$(adb shell pidof "$fixture_package")
adb shell am kill "$fixture_package"
for attempt in {1..15}; do
  if ! adb shell pidof "$fixture_package"; then
    break
  fi
  sleep 0.5
done
if adb shell pidof "$fixture_package"; then
  echo 'The background Activity process did not stop while the output picker stayed open' >&2
  exit 1
fi
tap 'Use this folder'
tap 'Allow'
find_control "Verified copy: $fixture_fingerprint"
test "$(adb shell pidof "$fixture_package")" != "$copy_picker_pid"
list_output > after-copy
copy_path=$(python3 - <<'PY'
import sys
from pathlib import Path

before = set(Path("before-copy").read_bytes().split(b"\0"))
after = set(Path("after-copy").read_bytes().split(b"\0"))
created = after - before
if len(created) != 1 or not before <= after:
    sys.exit("Expected exactly one new output file")
sys.stdout.buffer.write(created.pop())
PY
)
adb pull "$copy_path" copy.txt
cmp fixture.txt copy.txt
adb pull "$output_directory/rabbitden-verified-copy.txt" existing-after.txt
cmp existing.txt existing-after.txt
restart
find_control "Reopened verified copy: $fixture_fingerprint"
echo 'Android recovered the pending picker after process death and reopened its new verified copy without overwriting an existing empty file'

tap 'Release access'
find_control 'Retained read access unavailable'
stop
test "$(observed_identities)" = "$registered_observation"
adb shell run-as "$fixture_package" rm files/ra-check.json
start
find_control 'Retained read access unavailable'
if adb shell run-as "$fixture_package" test -e files/ra-check.json; then
  echo 'A revoked grant must not produce a new check' >&2
  exit 1
fi
tap 'Choose folder'
tap 'Use this folder'
tap 'Allow'
find_control "Reopened verified copy: $fixture_fingerprint"
stop
test "$(observed_identities)" = "$registered_observation"
test "$(adb exec-out cat "$fixture_document" | sha256sum | cut -d' ' -f1)" = "$fixture_digest"
adb exec-out cat "$fixture_directory/fixture.txt" | cmp shadow.txt -
echo 'Android retained the logical root and copy IDs and the selected byte observation through restart, revocation and regrant'


# Reuse the retained document grant with independently compressed synthetic
# bytes. The provider must keep its logical copy ID and save the outer SHA-256.
python3 - <<'PYFIXTURE'
import gzip
import io
from pathlib import Path
import zipfile

class Stream(io.BytesIO):
    def seek(self, *_):
        raise OSError("Fixture output is not seekable")

nes = Path("fixture.txt").read_bytes()
gba = bytearray(32 * 1024 * 1024)
gba[0xb2] = 0x96
gba[0xbd] = 0x51
gba[-1] = 0x37
for extension, image in [("nes", nes), ("gba", gba)]:
    cartridge = f"fixture.{extension}"
    Path(cartridge).write_bytes(image)
    stream = Stream()
    with zipfile.ZipFile(stream, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr(f"nested/{cartridge}", image)
    zip_bytes = stream.getvalue()
    assert b"PK\x07\x08" in zip_bytes, "Expected a streaming ZIP data descriptor"
    Path(f"{extension}.zip").write_bytes(zip_bytes)
    Path(f"{extension}.gz").write_bytes(gzip.compress(image, mtime=0))
PYFIXTURE

raw_fixture_fingerprint=$fixture_fingerprint
verify_compressed_cartridge() {
  local fixture=$1 compressed
  7z a -t7z -m0=LZMA2 -md=16m "$fixture.7z" "fixture.$fixture"
  for compressed in "$fixture.zip" "$fixture.7z" "$fixture.gz"; do
    adb push "$compressed" "$fixture_document"
    fixture_digest=$(sha256sum "$compressed" | cut -d' ' -f1)
    fixture_size=$(wc -c < "$compressed")
    adb shell run-as "$fixture_package" rm -f files/ra-check.json
    start
    find_control "Reopened verified copy: $raw_fixture_fingerprint"
    stop
    test "$(observed_identities)" = "$registered_observation"
    adb exec-out cat "$fixture_document" | cmp "$compressed" -
    list_output > compressed-outputs
    cmp after-copy compressed-outputs
  done
}

verify_compressed_cartridge nes
fixture_system=5
fixture_ra_hash=$(md5sum fixture.gba | cut -d' ' -f1)
verify_compressed_cartridge gba
echo 'Android verified ZIP, 7z, and gzip NES and 32 MiB Game Boy Advance hashes under the retained grant without changing source or output files'

fixture_page_game=105
adb push gba.7z "$fixture_document"
select_prepared_output_folder() {
  tap 'Prepare cartridge'
  tap 'Use this folder'
  tap 'Allow'
}
start
find_control "Reopened verified copy: $raw_fixture_fingerprint"
select_prepared_output_folder
find_control 'Copy could not be verified. Check the destination.'
list_output > unlisted-outputs
cmp after-copy unlisted-outputs

python3 - "$fixture_page_game" "$fixture_ra_hash" <<'PY'
import json
import sys
from pathlib import Path

game = int(sys.argv[1])
capture = dict(
    formatVersion=1, systemId=5, pageGameId=game, title="Synthetic Android cartridge",
    sourceUrl=f"https://retroachievements.org/game/{game}/hashes",
    capturedAt="2026-01-01T00:00:00Z", listedHashCount=1,
    hashes=[dict(md5=sys.argv[2], labels=["synthetic"])],
)
Path("catalog.json").write_text(json.dumps(capture))
PY
adb shell -T "run-as $fixture_package sh -c 'cat > files/ra-capture.json'" < catalog.json

# A blocked receipt rename must not report success or leave untracked output.
stop
adb shell run-as "$fixture_package" mv files/verified-copy.json files/raw-copy-receipt.json
adb shell run-as "$fixture_package" mkdir files/verified-copy.json
adb shell run-as "$fixture_package" touch files/verified-copy.json/blocked
start
archive_fingerprint="$(wc -c < gba.7z) $(sha256sum gba.7z | cut -d' ' -f1)"
find_control "Read through Rust: $archive_fingerprint"
select_prepared_output_folder
find_control 'Copy could not be verified. Check the destination.'
list_output > failed-receipt-outputs
cmp after-copy failed-receipt-outputs
stop
adb shell run-as "$fixture_package" rm -f files/verified-copy.json/blocked files/verified-copy.json.new
adb shell run-as "$fixture_package" rmdir files/verified-copy.json
adb shell run-as "$fixture_package" mv files/raw-copy-receipt.json files/verified-copy.json

prepared_name=rabbitden-prepared.gba
prepared_path="$output_directory/$prepared_name"
prepared_size=$(wc -c < fixture.gba)
prepared_digest=$(sha256sum fixture.gba | cut -d' ' -f1)
prepared_fingerprint="$prepared_size $prepared_digest"
start
find_control "Reopened verified copy: $raw_fixture_fingerprint"
select_prepared_output_folder
find_control "Verified copy: $prepared_fingerprint"
adb exec-out cat "$prepared_path" | cmp fixture.gba -
adb exec-out cat "$fixture_document" | cmp gba.7z -
adb exec-out cat "$copy_path" | cmp fixture.txt -
adb exec-out run-as "$fixture_package" cat files/verified-copy.json > prepared-receipt.json
python3 - "$fixture_page_game" "$fixture_ra_hash" "${registered_observation#* }" <<'PY'
import hashlib
import json
import sys
from pathlib import Path

receipt = json.loads(Path("prepared-receipt.json").read_bytes())
copy = receipt["preparation"]
assert copy["copyId"] == sys.argv[3]
assert copy["systemId"] == 5 and copy["extension"] == "gba"
assert copy["raHash"] == sys.argv[2] and copy["engineVersion"] == "12.5.0"
assert (copy["readerVersion"], copy["validatorVersion"]) == ("2", "2")
assert copy["sourceSha256"] == hashlib.sha256(Path("gba.7z").read_bytes()).hexdigest()
raw = Path("fixture.gba").read_bytes()
assert (copy["outputBytes"], copy["outputSha256"]) == (len(raw), hashlib.sha256(raw).hexdigest())
assert copy["listing"]["pageGameId"] == int(sys.argv[1])
assert copy["listing"]["captureSha256"] == hashlib.sha256(Path("catalog.json").read_bytes()).hexdigest()
PY
restart
find_control "Reopened verified copy: $prepared_fingerprint"
stop
echo 'Android refused an unlisted 7z cartridge, cleaned up an output whose receipt could not be saved, and reopened the verified output after retry'

configure_ppsspp_fixture() {
  local package=$1 configured=false
  # PPSSPP creates its own private directories on first start. Set the same
  # private storage choice as its setup UI before testing a separate launch.
  adb shell am start -W -n "$package/.PpssppActivity"
  adb shell am force-stop "$package"
  adb root
  if timeout 20s adb wait-for-device && [[ $(adb shell id -u | tr -d '\r') == 0 ]] &&
      adb shell sh -s <<'ANDROID'
set -eu
app_files=/data/user/0/org.ppsspp.ppsspp/files
private_storage=/storage/emulated/0/Android/data/org.ppsspp.ppsspp/files
marker="$app_files/memstick_dir.txt"
test -d "$app_files"
test -d "$private_storage"
test ! -e "$marker"
umask 077
printf %s "$private_storage" > "$marker"
chown "$(stat -c '%u:%g' "$app_files")" "$marker"
restorecon "$marker"
ANDROID
  then
    configured=true
  fi
  adb unroot
  timeout 20s adb wait-for-device
  test "$(adb shell id -u | tr -d '\r')" = 2000
  if [[ $configured != true ]]; then
    echo 'Could not configure private PPSSPP storage in the disposable emulator' >&2
    return 1
  fi
}

verify_ppsspp_handoff() (
  local ppsspp_package=org.ppsspp.ppsspp
  local psp_digest=7d83a5e28740699623a4e37feb118699e9e117e8c0277e5b4b50becc6154ddd6
  local apk_digest=dd702a31270ecd68db37afee311d6efe08b1d4da9601d2750ce1a73bbd316c3f
  local reviewed_output="$output_directory/rabbitden-verified-copy.pbp"
  local psp_fingerprint receipt_uri expected_boot_uri fixture_pid emulator_pid log_pid
  local recheck_pattern rechecks_before rechecks_after observed_boot=
  local attempt
  curl --proto '=https' --fail --silent --show-error --location --max-time 90 --max-filesize 80000000 \
    --output ppsspp.apk https://www.ppsspp.org/files/1_20_4/ppsspp.apk
  curl --proto '=https' --fail --silent --show-error --location --max-time 60 --max-filesize 200000 \
    --output EBOOT.PBP https://github.com/Saymond/PSP-apps/releases/download/v2.0-C/EBOOT.PBP
  printf '%s  %s\n' "$apk_digest" ppsspp.apk "$psp_digest" EBOOT.PBP | sha256sum --check
  adb install ppsspp.apk
  if ! adb shell dumpsys package "$ppsspp_package" | tr -d '\r' | grep -E 'versionName=v1\.20\.4$'; then
    echo 'The installed PPSSPP package did not report v1.20.4' >&2
    return 1
  fi
  configure_ppsspp_fixture "$ppsspp_package"

  local handoff_mode=true fixture_page_game=0
  psp_fingerprint="$(wc -c < EBOOT.PBP) $psp_digest"
  adb push EBOOT.PBP "$fixture_document"
  start
  find_control "Read through Rust: $psp_fingerprint"
  tap 'Save a copy'
  tap 'Use this folder'
  tap 'Allow'
  find_control "Reopened verified copy: $psp_fingerprint"
  adb exec-out cat "$reviewed_output" | cmp EBOOT.PBP -

  # Change one byte after the success state to exercise the pre-handoff recheck.
  cp EBOOT.PBP changed.pbp
  printf '\0' | dd of=changed.pbp bs=1 seek=1 conv=notrunc status=none
  test "$(wc -c < changed.pbp)" = "$(wc -c < EBOOT.PBP)"
  if cmp -s EBOOT.PBP changed.pbp; then
    echo 'Expected a same-size edit' >&2
    return 1
  fi
  adb push changed.pbp "$reviewed_output"
  tap 'Open verified copy in PPSSPP'
  find_control 'The saved copy changed or could not be read'
  if adb shell pidof "$ppsspp_package"; then
    echo 'PPSSPP opened a changed copy' >&2
    return 1
  fi
  adb push EBOOT.PBP "$reviewed_output"
  restart
  find_control "Reopened verified copy: $psp_fingerprint"
  fixture_pid=$(adb shell pidof "$fixture_package" | tr -d '\r')
  [[ $fixture_pid =~ ^[0-9]+$ ]]
  recheck_pattern="I/RabbitDenSmoke[[:space:]]*\\([[:space:]]*$fixture_pid\\): Reopened PPSSPP fixture copy after resume"
  receipt_uri=$(adb exec-out run-as "$fixture_package" cat files/verified-ppsspp-copy.json |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["document"])')
  [[ $receipt_uri == content://com.android.externalstorage.documents/* ]]
  expected_boot_uri=$(python3 - "$receipt_uri" <<'PY'
import re
import sys
from urllib.parse import urlsplit

# Other reserved characters in these synthetic IDs are already escaped by Android.
uri = urlsplit(sys.argv[1])
path = re.sub(r"[-.]", lambda match: f"%{ord(match[0]):02X}", uri.path)
print(uri._replace(path=path).geturl())
PY
  )

  # Capture startup as it happens. Graphics messages can overwrite the device
  # log buffer before a later dump sees the boot report.
  adb logcat -T 1 -v brief 'PPSSPP:V' 'PpssppActivity:V' 'AndroidRuntime:E' 'RabbitDenSmoke:I' '*:S' > ppsspp-log.txt &
  log_pid=$!
  trap 'kill "$log_pid" 2>/dev/null || true; wait "$log_pid" 2>/dev/null || true' EXIT
  tap 'Open verified copy in PPSSPP'
  for attempt in {1..45}; do
    emulator_pid=$(adb shell pidof "$ppsspp_package" 2>/dev/null | tr -d '\r') || true
    if [[ $emulator_pid =~ ^[0-9]+$ ]]; then
      if observed_boot=$(grep -E "\\([[:space:]]*$emulator_pid\\):" ppsspp-log.txt |
          grep -F "Booted $expected_boot_uri..."); then
        break
      fi
    fi
    sleep 1
  done
  if [[ -z $observed_boot ]]; then
    tail -60 ppsspp-log.txt >&2
    echo 'PPSSPP did not report booting the verified document' >&2
    return 1
  fi
  printf '%s\n' "$observed_boot"
  adb shell dumpsys activity activities | grep 'topResumedActivity' | grep -F "$ppsspp_package/"
  adb shell input keyevent KEYCODE_HOME
  rechecks_before=$(grep -Ec "$recheck_pattern" ppsspp-log.txt) || true
  adb shell am start -W --activity-reorder-to-front --activity-single-top \
    -n "$fixture_package/.StorageSmokeActivity" --ez ppsspp-handoff true
  test "$(adb shell pidof "$fixture_package" | tr -d '\r')" = "$fixture_pid"
  find_control 'Copy verified after return'
  for attempt in {1..10}; do
    rechecks_after=$(grep -Ec "$recheck_pattern" ppsspp-log.txt) || true
    if ((rechecks_after > rechecks_before)); then
      break
    fi
    sleep 0.5
  done
  if ((rechecks_after <= rechecks_before)); then
    echo 'The fixture did not report a fresh copy check after task re-entry' >&2
    return 1
  fi
  test "$(adb shell pidof "$fixture_package" | tr -d '\r')" = "$fixture_pid"
  adb exec-out cat "$fixture_document" | cmp EBOOT.PBP -
  adb exec-out cat "$reviewed_output" | cmp EBOOT.PBP -
  adb shell am force-stop "$ppsspp_package"
  echo 'PPSSPP booted the verified Android output. The fixture reopened it after task re-entry and both files retained their bytes.'
)

if [[ ${RABBITDEN_SMOKE_PPSSPP:-false} == true ]]; then
  verify_ppsspp_handoff
fi
