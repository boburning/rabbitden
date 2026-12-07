#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Retry the Android Library journey once, on a fresh emulator, after a known
# WebView renderer or read-only smoke-control startup crash. Check the crash
# buffer from the start of the failed journey and require each signature to
# appear within a single crash record.
set -euo pipefail

apk=$1
android_build=$2
memory_mib=$3
script_dir=$(dirname "$0")
device=(adb -s emulator-5554)

start=$("${device[@]}" shell "date '+%m-%d %H:%M:%S.000'" | tr -d '\r')
status=0
bash "$script_dir/app-library.sh" "$apk" "$android_build" || status=$?
if (( status == 0 )); then
  exit 0
fi

if ! signature=$("${device[@]}" logcat -b crash -d -T "$start" -v threadtime 2>/dev/null | awk '
  function finish_record() {
    if (renderer && uffd) found_renderer = 1
    if (query && segv && bridge && jvm) found_control = 1
  }
  $3 !~ /^[0-9]+$/ || $4 !~ /^[0-9]+$/ || $5 != "F" || $6 != "DEBUG" || $7 != ":" { next }
  /\*\*\* \*\*\* \*\*\*/ {
    finish_record()
    writer = $3 ":" $4
    renderer = uffd = query = segv = bridge = jvm = 0
  }
  ($3 ":" $4) != writer { next }
  /Cmdline: .*:sandboxed_process/ { renderer = 1 }
  /art::KernelSupportsUffd/ { uffd = 1 }
  /Cmdline: app_process(64)? \/system\/bin com\.android\.commands\.am\.Am instrument -w -r -e disableAnalytics true -e class io\.github\.boburning\.rabbitden\.smokedriver\.SmokeControls#findControl([[:space:]]|$)/ { query = 1 }
  /signal 11 \(SIGSEGV\)/ { segv = 1 }
  /libnativebridge\.so \(OpenSystemLibrary[+)]/ { bridge = 1 }
  /libart\.so \(JNI_CreateJavaVM[+)]/ { jvm = 1 }
  END {
    finish_record()
    if (found_control) print "control"
    else if (found_renderer) print "renderer"
    else exit 1
  }
'); then
  exit "$status"
fi

case "$signature" in
  control) notice='The smoke-control query client crashed while starting its Java VM. Retrying the Library journey once on a fresh emulator.' ;;
  renderer) notice='The known WebView renderer crash (art::KernelSupportsUffd) was found after the Library journey failed. Retrying once on a fresh emulator.' ;;
esac
printf '::warning::%s\n' "$notice"
printf -- '- %s\n' "$notice" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
timeout --kill-after=2s 10s "${device[@]}" emu kill || true
for _ in {1..30}; do
  pgrep -f 'qemu-system.*rabbitden-storage' >/dev/null || break
  sleep 1
done
if pgrep -f 'qemu-system.*rabbitden-storage' >/dev/null; then
  printf 'The emulator did not exit before the retry.\n' >&2
  exit 1
fi
bash "$script_dir/boot.sh" "$memory_mib"
bash "$script_dir/app-library.sh" "$apk" "$android_build"
