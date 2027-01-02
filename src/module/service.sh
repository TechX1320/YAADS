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
unmanaged_dump() {
    dump=$(dumpsys device_policy) || return 1
    printf '%s\n' "$dump" | awk '
    {
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", $0)
        if ($0 == "") next
        if (++n == 1 && $0 == "Current Device Policy Manager state:") title=1
        if (checknext) { if ($0 == "mPasswordOwner=-1") empty=1; checknext=0 }
        if ($0 ~ /^Enabled Device Admins \(User /) admins++
        if ($0 == "Enabled Device Admins (User 0, provisioningState: 0):") checknext=1
        if ($0 == "Immutable state:") immutable=1
        if ($0 == "mHasFeature=true") feature=1
        if ($0 == "mAppsSuspended=false") suspended=1
        if ($0 == "mUserSetupComplete=true") setup=1
        if ($0 == "mAffiliationIds={}") affiliated=1
        if ($0 == "Constants:") constants=1
        if ($0 == "Stats:") stats=1
        if ($0 ~ /^Encryption Status: /) encryption=1
        if ($0 ~ /^Logout user: /) logout=1
        line=tolower($0)
        if (line ~ /^(device owner:|profile owner|is device managed: true|removing device admins|mdelegationmap=)/ ||
            line ~ /permission denial|permission denied|securityexception/) bad=1
    }
    END { exit !(title && admins==1 && empty && immutable && feature && suspended && setup &&
                 affiliated && constants && stats && encryption && logout && !bad) }
    '
}
no_owners() {
    first_ok=1
    owners=$(dpm list-owners 2>/dev/null) || first_ok=0
    case "$owners" in
        'no owners'|'0 owners') [ "$first_ok" = 1 ] && return 0 ;;
        ''|'Unknown command'*) ;;
        *) return 1 ;;
    esac
    second=$(cmd device_policy list-owners 2>/dev/null) || return 1
    case "$second" in
        'no owners'|'0 owners') return 0 ;;
        '') ;;
        *) return 1 ;;
    esac
    [ "$first_ok" = 1 ] && [ -z "$owners" ] && [ "$(getprop ro.build.version.sdk)" -ge 36 ] 2>/dev/null && unmanaged_dump
}
users=$(pm list users) || { status user-query-failed; exit 0; }
[ "$(am get-current-user)" = 0 ] && [ "$(printf '%s\n' "$users" | grep -c 'UserInfo{')" = 1 ] &&
    printf '%s\n' "$users" | grep -q 'UserInfo{0:' || { status user-check-failed; exit 0; }
no_owners || { status user-or-policy-check-failed; exit 0; }
# Check actual supervision at boot, including when the OS adds the
# infrastructure package without enabling supervision. Do not modify it.
supervision_clear() {
    pkgs=$(pm list packages --user 0) || return 1
    printf '%s\n' "$pkgs" | grep -qx 'package:android' || return 1
    if printf '%s\n' "$pkgs" | grep -qiE 'familylink|kidsmanagement|parentalcontrols'; then return 1; fi
    preload=0
    if printf '%s\n' "$pkgs" | grep -qi 'com.google.android.gms.supervision'; then
        printf '%s\n' "$pkgs" | grep -qx 'package:com.google.android.gms.supervision' || return 1
        preload=1
    fi
    sdk=$(getprop ro.build.version.sdk) || return 1
    case "$sdk" in ''|*[!0-9]*) return 1 ;; esac
    if [ "$preload" = 0 ]; then
        [ "$sdk" -ge 35 ] || return 0
        svc=$(service check supervision) || return 1
        case "$svc" in
            'Service supervision: not found') return 0 ;;
            'Service supervision: found') ;;
            *) return 1 ;;
        esac
    fi
    dump=$(dumpsys supervision) || return 1
    printf '%s\n' "$dump" | awk '
        { gsub(/^[[:space:]]+|[[:space:]]+$/, "", $0); if ($0 != "") rows[++n]=$0 }
        END { exit !(n==6 && rows[1]=="SupervisionService state:" && rows[2]=="User 0:" &&
            rows[3]=="supervisionEnabled: false" && rows[4]=="supervisionAppPackage: null" &&
            rows[5]=="supervisionLockScreenEnabled: false" && rows[6]=="supervisionLockScreenOptions: null") }
    '
}
supervision_clear || { status supervision-check-failed; exit 0; }
@CAP@
@MODE_SCRIPT@
