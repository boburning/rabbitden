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
image='system-images;android-36.1;google_apis_ps16k;x86_64'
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
if observed != (4, 0, 0, 0):
    raise SystemExit(f'Unreviewed Android test image revision {observed}; expected revision 4')
print(f'Reviewed Android test image: {sys.argv[2]}, revision 4')
PY
"$command_tools/avdmanager" create avd --name rabbitden-storage --package "$image" \
  --device pixel_2 --path "$ANDROID_AVD_HOME/rabbitden-storage.avd"
sed -n 's/^hw\.ramSize=/Generated AVD hw.ramSize=/p' "$ANDROID_AVD_HOME/rabbitden-storage.avd/config.ini"
# The API 36.1 image generates a data partition too small to install the app.
avd_config="$ANDROID_AVD_HOME/rabbitden-storage.avd/config.ini"
sed -i '/^disk\.dataPartition\.size=/d' "$avd_config"
printf 'disk.dataPartition.size=6G\n' >> "$avd_config"
sed -n 's/^disk\.dataPartition\.size=/Configured AVD data partition: /p' "$avd_config"
emulator="$ANDROID_HOME/emulator/emulator"
sed -n 's/^Pkg\.Revision=/Android emulator revision: /p' "$ANDROID_HOME/emulator/source.properties"
# The API 36.1 guest graphics mapper asserts that the host does not offer
# ReadColorBufferDma; with it, surfaceflinger aborts and system services restart.
"$emulator" -list-avds | grep -Fx rabbitden-storage
adb start-server
printf "Requested emulator RAM: %s MiB\n" "$memory_mib"
emulator_log="$RUNNER_TEMP/emulator.log"
device=(adb -s emulator-5554)
trap 'tail -80 "$emulator_log"' ERR

stop_unhealthy_boot() {
  timeout --kill-after=2s 8s "${device[@]}" emu kill || true
  for stop_check in {1..20}; do
    if ! kill -0 "$emulator_pid" 2>/dev/null; then
      wait "$emulator_pid" || true
      return
    fi
    sleep 0.5
  done
  printf 'The unhealthy emulator did not stop.\n' >&2
  return 1
}

for boot_attempt in 1 2; do
  boot_flags=()
  if (( boot_attempt == 2 )); then
    boot_flags=(-wipe-data)
  fi
  "$emulator" -avd rabbitden-storage -port 5554 -no-window -no-audio \
    -no-snapshot -gpu swiftshader -accel on -memory "$memory_mib" \
    -feature -ReadColorBufferDma "${boot_flags[@]}" > "$emulator_log" 2>&1 &
  emulator_pid=$!
  boot_completed=false
  for boot_check in {1..90}; do
    kill -0 "$emulator_pid"
    if [[ "$("${device[@]}" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then
      boot_completed=true
      break
    fi
    sleep 2
  done
  if [[ "$boot_completed" != true ]]; then
    printf 'The Android test emulator did not finish booting.\n' >&2
    tail -80 "$emulator_log"
    exit 1
  fi
  test "$("${device[@]}" shell getconf PAGE_SIZE | tr -d '\r')" = 16384
  "${device[@]}" shell wm dismiss-keyguard
  "${device[@]}" shell df -h /data | sed 's/^/Guest data partition: /'

  # SystemUI's startup timeout can arrive after sys.boot_completed.
  systemui_failed=false
  for health_check in {0..12}; do
    boot_anrs=$("${device[@]}" logcat -b events -d -s am_anr)
    focus=$("${device[@]}" shell dumpsys window | sed -n '/mCurrentFocus=/p')
    if [[ "$boot_anrs" == *',com.android.systemui,'* ||
          "$focus" == *'Application Not Responding: com.android.systemui}'* ]]; then
      systemui_failed=true
      break
    fi
    if (( health_check < 12 )); then
      sleep 2
    fi
  done
  if [[ "$systemui_failed" == true ]]; then
    printf 'Android SystemUI failed during emulator boot attempt %s.\n' "$boot_attempt" >&2
    printf '%s\n%s\n' "$boot_anrs" "$focus" >&2
    tail -80 "$emulator_log"
    if (( boot_attempt == 2 )); then
      exit 1
    fi
    stop_unhealthy_boot
    mv -- "$emulator_log" "$RUNNER_TEMP/emulator-initial-boot.log"
    printf 'Starting one clean Android test emulator after the boot failure.\n'
    continue
  fi
  "${device[@]}" shell -T grep '^MemTotal:' /proc/meminfo
  printf 'Android image fingerprint:\n'
  "${device[@]}" shell getprop ro.build.fingerprint || true
  printf 'Android WebView provider and version:\n'
  "${device[@]}" shell dumpsys webviewupdate | sed -n '1,80p' || true
  exit 0
done
