#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Poll the real accessibility tree and return the center of a visible node.
find_control() {
  local label=$1
  local max_attempts=${2:-15}
  local match=${3:-exact}
  for ((attempt=1; attempt<=max_attempts; attempt++)); do
    if adb shell rm -f /sdcard/rabbitden-smoke-ui.xml &&
        adb shell uiautomator dump /sdcard/rabbitden-smoke-ui.xml >/dev/null &&
        adb shell test -s /sdcard/rabbitden-smoke-ui.xml &&
        adb exec-out cat /sdcard/rabbitden-smoke-ui.xml > ui.xml &&
        python3 - "$label" "$match" <<'PY'
import re
import sys
import xml.etree.ElementTree as ET

label = sys.argv[1].casefold()
match = sys.argv[2]
try:
    root = ET.parse("ui.xml").getroot()
except ET.ParseError:
    sys.exit(1)
for node in root.iter("node"):
    names = [node.get(attribute, "").casefold() for attribute in ("text", "content-desc")]
    if label not in names and (match != "contains" or not any(label in name for name in names)):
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
  local picker_component='' picker_package focus resumed retry
  for retry in {1..3}; do
    picker_component=$(adb shell cmd package resolve-activity --brief -a android.intent.action.OPEN_DOCUMENT_TREE | tr -d '\r' | tail -n 1) || true
    if [[ $picker_component == */* ]]; then break; fi
    sleep 1
  done
  if [[ $picker_component != */* ]]; then
    echo 'Could not resolve the Android folder picker' >&2
    return 1
  fi
  picker_package=${picker_component%%/*}
  for retry in {1..5}; do
    focus=$(adb shell dumpsys window | sed -n '/mCurrentFocus=/p') || true
    resumed=$(adb shell dumpsys activity activities | sed -n '/topResumedActivity=/p') || true
    # Back can navigate up inside the picker. Once it returns to the fixture,
    # wait for the cancellation state without pressing Back in the fixture.
    if [[ $focus == *" $picker_package/"* && $resumed == *" $picker_package/"* ]]; then
      adb shell input keyevent KEYCODE_BACK
    fi
    if find_control "$label" 2 >/dev/null 2>&1; then
      return 0
    fi
  done
  find_control "$label"
}
