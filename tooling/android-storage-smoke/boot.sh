#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
memory_mib=${1:-4096}
export PATH="$ANDROID_HOME/platform-tools:$PATH"
echo "$ANDROID_HOME/platform-tools" >> "$GITHUB_PATH"
export ANDROID_SDK_HOME="$RUNNER_TEMP"
export ANDROID_USER_HOME="$RUNNER_TEMP/.android"
export ANDROID_EMULATOR_HOME="$ANDROID_USER_HOME"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
mkdir -p "$ANDROID_AVD_HOME"
sudo chmod a+rw /dev/kvm # Disposable hosted runner
image='system-images;android-36;google_apis_ps16k;x86_64'
command_tools="$ANDROID_HOME/cmdline-tools/latest/bin"
"$command_tools/sdkmanager" --install emulator "$image" 'ndk;28.2.13676358' \
  'platforms;android-36' 'build-tools;35.0.1'
python3 - "$ANDROID_HOME/${image//;/\/}/package.xml" "$image" <<'PY'
import sys
import xml.etree.ElementTree as ET

package = ET.parse(sys.argv[1]).getroot().find('localPackage')
if package is None or package.get('path') != sys.argv[2]:
    raise SystemExit('Unexpected Android test image package')
revision = package.find('revision')
if revision is None:
    raise SystemExit('Android test image has no revision')
observed = tuple(int(revision.findtext(part, '0')) for part in ('major', 'minor', 'micro', 'preview'))
if observed != (7, 0, 0, 0):
    raise SystemExit(f'Unreviewed Android test image revision {observed}; expected revision 7')
print(f'Reviewed Android test image: {sys.argv[2]}, revision 7')
PY
"$command_tools/avdmanager" create avd --name rabbitden-storage --package "$image" \
  --device pixel_2 --path "$ANDROID_AVD_HOME/rabbitden-storage.avd"
sed -n 's/^hw\.ramSize=/Generated AVD hw.ramSize=/p' "$ANDROID_AVD_HOME/rabbitden-storage.avd/config.ini"
emulator="$ANDROID_HOME/emulator/emulator"
"$emulator" -list-avds | grep -Fx rabbitden-storage
adb start-server
printf "Requested emulator RAM: %s MiB\n" "$memory_mib"
"$emulator" -avd rabbitden-storage -no-window -no-audio \
  -no-snapshot -gpu swiftshader -accel on -memory "$memory_mib" > "$RUNNER_TEMP/emulator.log" 2>&1 &
emulator_pid=$!
trap 'tail -80 "$RUNNER_TEMP/emulator.log"' ERR
for attempt in {1..90}; do
  kill -0 "$emulator_pid"
  if [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then
    test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
    adb shell -T grep '^MemTotal:' /proc/meminfo
    printf 'Android image fingerprint:\n'
    adb shell getprop ro.build.fingerprint || true
    printf 'Android WebView provider and version:\n'
    adb shell dumpsys webviewupdate | sed -n '1,80p' || true
    adb shell wm dismiss-keyguard
    exit 0
  fi
  sleep 2
done
tail -80 "$RUNNER_TEMP/emulator.log"
exit 1
