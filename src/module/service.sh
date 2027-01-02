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
no_owners() {
    owners=$(dpm list-owners 2>/dev/null) || owners=
    case "$owners" in
        'no owners'|'0 owners') return 0 ;;
        ''|'Unknown command'*) ;;
        *) return 1 ;;
    esac
    owners=$(cmd device_policy list-owners 2>/dev/null) || return 1
    case "$owners" in 'no owners'|'0 owners') return 0 ;; *) return 1 ;; esac
}
[ "$(am get-current-user)" = 0 ] && [ "$(pm list users | grep -c 'UserInfo{')" = 1 ] && no_owners || { status user-or-policy-check-failed; exit 0; }
@CAP@
@MODE_SCRIPT@
