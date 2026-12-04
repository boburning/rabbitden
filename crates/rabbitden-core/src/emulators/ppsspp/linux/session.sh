#!/bin/sh

# This supervisor is PID 1 inside the sandbox. Its exit closes the namespace.
trap 'exit 1' HUP INT TERM
supervisor=$$
exec 3<&0

# A closed control pipe before setup completes must not start the emulator.
IFS= read -r start <&3 && [ "$start" = play ] || exit 1
(
    IFS= read -r ignored <&3 || :
    kill -TERM "$supervisor"
) &

"$@" </dev/null 3<&- &
emulator=$!
wait "$emulator"
