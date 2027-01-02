#!/system/bin/sh
MODDIR=${0%/*}
status() { printf '%s\n' "$1" > "$MODDIR/status.txt"; }
status waiting
n=0
while [ "$(getprop sys.boot_completed)" != 1 ]; do
    n=$((n+1))
    if [ "$n" -ge 90 ]; then status boot-timeout; exit 0; fi
    sleep 2
done
[ ! -f "$MODDIR/disable" ] && [ ! -f "$MODDIR/remove" ] || exit 0
@BIND@
[ "$(yaads_identity)" = "@HASH@" ] || { status wrong-device-or-build; exit 0; }
[ "$(am get-current-user)" = 0 ] && [ "$(pm list users | grep -c 'UserInfo{')" = 1 ] && [ "$(dpm list-owners)" = 'no owners' ] || { status user-or-policy-check-failed; exit 0; }
@CAP@
@MODE_SCRIPT@
