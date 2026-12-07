#!/usr/bin/env bash
# Run the Android Library journey. Retry it once, on a fresh emulator, only
# after the known API 36 revision 7 crash: ART's metrics reporter probes
# userfaultfd (art::KernelSupportsUffd) inside WebView's sandboxed renderer,
# which kills the renderer at random. Any other failure fails immediately.
set -euo pipefail

apk=$1
android_build=$2
memory_mib=$3
script_dir=$(dirname "$0")

if bash "$script_dir/app-library.sh" "$apk" "$android_build"; then
  exit 0
fi

crash=$(adb -s emulator-5554 logcat -b crash -d -v threadtime 2>/dev/null || true)
if ! grep -q 'sandboxed_process' <<<"$crash" || ! grep -q 'art::KernelSupportsUffd' <<<"$crash"; then
  exit 1
fi

notice='The known WebView renderer crash (art::KernelSupportsUffd) ended the Library journey. Retrying once on a fresh emulator.'
printf '::warning::%s\n' "$notice"
printf -- '- %s\n' "$notice" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
timeout --kill-after=2s 10s adb -s emulator-5554 emu kill || true
for _ in {1..30}; do
  adb devices | grep -q '^emulator-5554' || break
  sleep 1
done
bash "$script_dir/boot.sh" "$memory_mib"
bash "$script_dir/app-library.sh" "$apk" "$android_build"
