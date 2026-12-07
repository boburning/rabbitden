#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Run the Android Library journey. Retry it once, on a fresh emulator, only when
# the crash buffer since the journey started holds the known API 36 revision 7
# WebView renderer crash: a crash in art::KernelSupportsUffd on ART's metrics
# thread inside WebView's sandboxed renderer. Its root cause is not established.
# The signature does not prove that this crash caused the failure, so an
# intermittent failure in the same attempt can pass on the retry. Without the
# signature, or on a second failure, the run fails.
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

# Require both markers inside one sandboxed-renderer crash record.
if ! "${device[@]}" logcat -b crash -d -T "$start" -v threadtime 2>/dev/null | awk '
  /\*\*\* \*\*\* \*\*\*/ { renderer = 0 }
  /Cmdline: .*:sandboxed_process/ { renderer = 1 }
  renderer && /art::KernelSupportsUffd/ { found = 1 }
  END { exit found ? 0 : 1 }
'; then
  exit "$status"
fi

notice='The known WebView renderer crash (art::KernelSupportsUffd) was found after the Library journey failed. Retrying once on a fresh emulator.'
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
