#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later

ppsspp_fixture_package=org.ppsspp.ppsspp
ppsspp_fixture_pbp_sha256=7d83a5e28740699623a4e37feb118699e9e117e8c0277e5b4b50becc6154ddd6

set_ppsspp_fixture_adb_uid() {
  local expected_uid=$1 command=$2 attempt uid
  for attempt in {1..8}; do
    if uid=$(timeout --kill-after=1s 3s adb shell id -u | tr -d '\r'); then
      if [[ $uid == "$expected_uid" ]]; then
        printf 'PPSSPP fixture shell UID %s\n' "$uid"
        return 0
      fi
      if [[ $uid == 0 || $uid == 2000 ]]; then
        # adbd may close the command transport while restarting. Check the new shell UID.
        timeout --kill-after=1s 3s adb "$command" || true
      fi
    fi
    sleep 1
  done
  echo "ADB did not reconnect with shell UID $expected_uid" >&2
  return 1
}

configure_ppsspp_fixture() {
  local package=$1 configured=false
  # PPSSPP creates its own private directories on first start. Set the same
  # private storage choice as its setup UI before testing a separate launch.
  adb shell am start -W -n "$package/.PpssppActivity"
  adb shell am force-stop "$package"
  if set_ppsspp_fixture_adb_uid 0 root &&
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
  set_ppsspp_fixture_adb_uid 2000 unroot || return 1
  if [[ $configured != true ]]; then
    echo 'Could not configure private PPSSPP storage in the disposable emulator' >&2
    return 1
  fi
}

install_ppsspp_fixture() {
  local apk_digest=dd702a31270ecd68db37afee311d6efe08b1d4da9601d2750ce1a73bbd316c3f
  curl --proto '=https' --fail --silent --show-error --location --max-time 90 --max-filesize 80000000 \
    --output ppsspp.apk https://www.ppsspp.org/files/1_20_4/ppsspp.apk
  curl --proto '=https' --fail --silent --show-error --location --max-time 60 --max-filesize 200000 \
    --output EBOOT.PBP https://github.com/Saymond/PSP-apps/releases/download/v2.0-C/EBOOT.PBP
  printf '%s  %s\n' "$apk_digest" ppsspp.apk "$ppsspp_fixture_pbp_sha256" EBOOT.PBP | sha256sum --check
  adb install ppsspp.apk
  if ! adb shell dumpsys package "$ppsspp_fixture_package" | tr -d '\r' | grep -E 'versionName=v1\.20\.4$'; then
    echo 'The installed PPSSPP package did not report v1.20.4' >&2
    return 1
  fi
  configure_ppsspp_fixture "$ppsspp_fixture_package"
}
