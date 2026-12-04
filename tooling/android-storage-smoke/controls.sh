#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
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
    name = node.get("text") or node.get("content-desc") or ""
    if name.casefold() != label:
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
