#!/bin/sh

# This supervisor is PID 1 inside the sandbox. Its exit closes the namespace.
trap 'exit 1' HUP INT TERM
supervisor=$$
exec 3<&0

# Report completed setup before reading permission to start play.
printf '%s\n' ready
IFS= read -r start <&3 && [ "$start" = play ] || exit 1
(
    IFS= read -r ignored <&3 || :
    kill -TERM "$supervisor"
) &

"$@" </dev/null >/dev/null 3<&- &
emulator=$!
wait "$emulator"
