#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
export PATH="$ANDROID_HOME/platform-tools:$PATH"
echo "$ANDROID_HOME/platform-tools" >> "$GITHUB_PATH"
export ANDROID_SDK_HOME="$RUNNER_TEMP"
export ANDROID_USER_HOME="$RUNNER_TEMP/.android"
export ANDROID_EMULATOR_HOME="$ANDROID_USER_HOME"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
mkdir -p "$ANDROID_AVD_HOME"
sudo chmod a+rw /dev/kvm # Disposable hosted runner
image='system-images;android-35;google_apis_ps16k;x86_64'
command_tools="$ANDROID_HOME/cmdline-tools/12.0/bin"
if [[ ! -x "$command_tools/sdkmanager" ]]; then
  command_tools="$ANDROID_HOME/cmdline-tools/latest/bin"
fi
"$command_tools/sdkmanager" --install emulator "$image" 'ndk;28.2.13676358'
"$command_tools/avdmanager" create avd --name rabbitden-storage --package "$image" \
  --device pixel_2 --path "$ANDROID_AVD_HOME/rabbitden-storage.avd"
emulator="$ANDROID_HOME/emulator/emulator"
"$emulator" -list-avds | grep -Fx rabbitden-storage
adb start-server
"$emulator" -avd rabbitden-storage -no-window -no-audio \
  -no-snapshot -gpu swiftshader -accel on > "$RUNNER_TEMP/emulator.log" 2>&1 &
emulator_pid=$!
trap 'tail -80 "$RUNNER_TEMP/emulator.log"' ERR
for attempt in {1..90}; do
  kill -0 "$emulator_pid"
  if [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then
    test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
    adb shell wm dismiss-keyguard
    exit 0
  fi
  sleep 2
done
tail -80 "$RUNNER_TEMP/emulator.log"
exit 1
