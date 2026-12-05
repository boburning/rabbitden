#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Shared by the fixture and the real application. AndroidX owns UI lookup and waiting.
build_control_driver() {
  "$source_dir/gradlew" --no-daemon -p "$source_dir" \
    --project-cache-dir "$scratch/gradle-project" -PsmokeBuildDir="$scratch/android-build" \
    :driver:assembleDebug :driver:assembleDebugAndroidTest
}

install_control_driver() {
  control_app_package=$1
  local build_dir=${2:-$scratch/android-build}
  adb install "$build_dir/driver/outputs/apk/debug/driver-debug.apk"
  adb install "$build_dir/driver/outputs/apk/androidTest/debug/driver-debug-androidTest.apk"
}

adb_diagnostic() {
  timeout --kill-after=2s 10s adb "$@"
}

report_android_state() {
  local app_package=$1 phase=$2 observed_package
  {
    printf 'Android smoke state: %s\n' "$phase"
    for observed_package in "$app_package" io.github.boburning.rabbitden.smokedriver; do
      printf 'Process IDs for %s:\n' "$observed_package"
      adb_diagnostic shell pidof "$observed_package" || true
    done
    adb_diagnostic shell dumpsys activity activities | sed -n '/topResumedActivity=/p' || true
    adb_diagnostic shell dumpsys window | sed -n '/mCurrentFocus=/p; /mFocusedApp=/p' || true
  } >&2
}

report_android_failure() {
  local app_package=$1 observed_package
  {
    report_android_state "$app_package" 'failure'
    adb_diagnostic get-state || true
    adb_diagnostic shell pm list instrumentation io.github.boburning.rabbitden.smokedriver || true
    adb_diagnostic shell pm list packages -U "$app_package" || true
    for observed_package in "$app_package" io.github.boburning.rabbitden.smokedriver; do
      printf 'Recent process exits for %s:\n' "$observed_package"
      adb_diagnostic shell dumpsys activity exit-info "$observed_package" | sed -n '1,80p' || true
    done
    # Retain ANR reasons separately from noisy graphics and lifecycle messages.
    printf 'Last Android activity ANR:\n'
    adb_diagnostic shell -T dumpsys -t 5 activity lastanr | sed -n '1,240p' || true
    printf 'Last Android window ANR:\n'
    adb_diagnostic shell -T dumpsys -t 5 window lastanr | sed -n '1,160p' || true
    printf 'Retained Android ANR events:\n'
    adb_diagnostic logcat -b events -d -v threadtime 'am_anr:I' '*:S' | tail -60 || true
    # Keep native stacks separate so lifecycle traffic cannot crowd out the crash evidence.
    printf 'Recent Android crash buffer:\n'
    adb_diagnostic logcat -b crash -d -t 200 -v threadtime || true
    printf 'Android image fingerprint:\n'
    adb_diagnostic shell getprop ro.build.fingerprint || true
    printf 'Android WebView provider and version:\n'
    adb_diagnostic shell dumpsys webviewupdate | sed -n '1,80p' || true
    # Lifecycle/kill events can explain an app returning Home without a crash-buffer entry.
    adb_diagnostic logcat -b main -b system -b events -b crash -d -t 400 -v threadtime || true
    # These remain available when the emulator has disconnected from adb.
    printf 'Host memory and largest resident processes:\n'
    free -m || true
    ps -eo pid,ppid,rss,comm --sort=-rss | sed -n '1,16p' || true
    if [[ -n ${RUNNER_TEMP:-} && -f "${RUNNER_TEMP:-}/emulator.log" ]]; then
      printf 'Recent emulator output:\n'
      tail -100 "$RUNNER_TEMP/emulator.log" || true
    fi
  } >&2
}

report_control_failure() {
  cat "$scratch/control-result.txt" >&2 || true
  # UI Automator captures the tree only after failure; it never drives actions from this XML.
  adb_diagnostic exec-out run-as io.github.boburning.rabbitden.smokedriver cat files/control-window.xml >&2 || true
}

instrument_control() {
  local method=$1 label=$2 seconds=${3:-15} match=${4:-exact} scope=${5:-app}
  local output="$scratch/control-result.txt" quoted_label status
  local -a extra=()
  printf 'Android control: %s; scope=%s; label=%s\n' "$method" "$scope" "$label" >&2
  report_android_state "${control_app_package:?Install the control driver first}" 'before instrumentation'
  # adb shell joins its arguments for the device shell. Preserve labels as one literal argument.
  printf -v quoted_label "'%s'" "${label//\'/\'\\\'\'}"
  if [[ $method == setTextControl ]]; then
    local quoted_value
    printf -v quoted_value "'%s'" "${6//\'/\'\\\'\'}"
    extra=(-e value "$quoted_value")
  fi
  if timeout --kill-after=2s "$((seconds + 30))s" adb shell am instrument -w -r \
      -e disableAnalytics true \
      -e class "io.github.boburning.rabbitden.smokedriver.SmokeControls#$method" \
      -e appPackage "${control_app_package:?Install the control driver first}" \
      -e label "$quoted_label" -e timeoutMs "$((seconds * 1000))" -e match "$match" -e scope "$scope" \
      "${extra[@]}" \
      io.github.boburning.rabbitden.smokedriver.test/androidx.test.runner.AndroidJUnitRunner \
      > "$output" 2>&1; then
    status=0
  else
    status=$?
  fi
  if (( status != 0 )); then
    printf 'Android instrumentation command failed with status %s.\n' "$status" >&2
    report_control_failure
    if (( status == 124 || status == 137 )); then
      adb_diagnostic shell am force-stop io.github.boburning.rabbitden.smokedriver || true
    fi
    return "$status"
  fi
  # am instrument can exit zero for a failed or missing test. Require the runner's one-test success.
  if ! tr -d '\r' < "$output" | grep -Fx 'OK (1 test)' >/dev/null ||
      ! tr -d '\r' < "$output" | grep -Fx 'INSTRUMENTATION_CODE: -1' >/dev/null; then
    report_control_failure
    return 1
  fi
}

find_control() {
  instrument_control findControl "$1" "${2:-15}" "${3:-exact}"
}

find_picker_control() {
  instrument_control findControl "$1" "${2:-15}" "${3:-exact}" picker
}

tap() {
  instrument_control tapControl "$1"
}

set_control_text() {
  instrument_control setTextControl "$1" 15 contains app "$2"
}

tap_picker() {
  instrument_control tapControl "$1" 15 exact picker
}

activate_control_with_keyboard() {
  instrument_control activateWithKeyboard "$1"
}

cancel_folder_picker() {
  instrument_control cancelFolderPicker "$1"
}
