#!/bin/sh
set -eu
[ -f ./FAKE ] || exit 87
echo "$*" >>calls
if [ "$1" = devices ]; then
    echo 'List of devices attached'
    echo "${SERIAL:-TESTPHONE1} device product:fixture transport_id:${TRANSPORT:-5}"
    if [ -e multiple ];then echo "SECOND device transport_id:7"; fi
    exit 0
fi
[ "$1 $2 $3" = "-t ${TRANSPORT:-5} shell" ] || exit 89
cmd=$4
case "$cmd" in
  "cmd package resolve-activity "*) echo 'org.example.launcher/.Home';;
  "dumpsys gfxinfo org.example.launcher")
    echo 'Stats since: 123ns'
    if [ -e frames ];then echo 'Total frames rendered: 220'; echo 'Janky frames: 12 (5.45%)'
    else touch frames;echo 'Total frames rendered: 20';echo 'Janky frames: 2 (10%)';fi;;
  "getprop ro.build.fingerprint;"*) printf 'fixture\n%s\nfixture\n5.1\n' "${BUILD:-123}" ;;
  'getprop ro.build.version.sdk') echo "${API:-35}";;
  'getprop ro.build.version.release') echo 15;;
  'getprop ro.build.version.security_patch') echo 2026-03-01;;
  'getprop ro.product.device') echo "${DEVICE:-kebab}";;
  'getprop ro.product.model') echo "${MODEL:-OnePlus 8T}";;
  'getprop ro.build.characteristics') echo "${FORM:-phone}";;
  'getprop ro.soc.model') echo "fixture";;
  'uname -r') echo '5.1';;
  'id -u') echo "${UIDTEST:-2000}";;
  'getprop sys.boot_completed') echo 1;;
  'am get-current-user') echo "${USERTEST:-0}";;
  'pm list users') echo 'Users:';echo 'UserInfo{0:Owner:13} running';if [ -e multiuser ];then echo 'UserInfo{10:Other:10}';fi;;
  'dpm list-owners') printf '%s\n' "${DPM-no owners}";;
  'cmd device_policy list-owners') printf '%s\n' "${CMD_DPM-${DPM-no owners}}";;
  'pm has-feature android.software.device_admin') echo "${ADMIN_FEATURE:-true}";;
  'service check supervision') echo "Service supervision: ${SUPERVISION_SERVICE:-not found}";;
  'dumpsys supervision') printf '%s\n' "${SUPERVISION_DUMP:-}";;
  'service check device_policy') echo "Service device_policy: ${POLICY_SERVICE:-found}";;
  'dumpsys device_policy') printf '%s\n' "${POLICY_DUMP-Current Device Policy Manager state: Enabled Device Admins (User 0) mSupervisionComponent=null}";;
  'pm list packages --user 0') echo package:android;echo "package:${FAMILY:-com.test}";;
  'pm list packages -s -e --user 0') echo package:android; echo package:com.facebook.services; echo package:com.facebook.services.hacker;echo package:com.android.systemui;;
  'pm list packages -U --user 0') echo "package:org.private.game uid:10455";;
  'dumpsys package com.facebook.services') echo " User 0: installed=true enabled=$(cat app) suspended=false";;
  'pm disable-user --user 0 com.facebook.services')
      if [ -n "${NON_DISABLE:-}" ]; then
          echo 'Failure: package is non-disable'
          exit "$NON_DISABLE"
      fi
      echo 3 >app;;
  'pm default-state --user 0 com.facebook.services') echo 0 >app;;
  'pm enable --user 0 com.facebook.services') echo 1 >app;;
  'cat /proc/sys/kernel/random/boot_id') echo "${BOOT:-aaaaaaaa-bbbb-cccc-1111-123456789abc}";;
  'dumpsys battery') printf 'level: 78\nscale: 100\ntemperature: 275\nUSB powered: true\n';;
  'cat /proc/meminfo') printf 'MemTotal: 6400000 kB\nMemAvailable: 2955000 kB\n';;
  'df -k /data') echo "disk 0 0 0 93% /data";;
  'dumpsys batterystats -c --charged | grep '*) cat stats;;
  'settings --user 0 get '*)
     set -- $cmd
     if [ -e "$6" ];then cat "$6";else echo null;fi;;
  'settings --user 0 put '*)
     set -- $cmd
     echo "$7" >"$6"
     if [ -e fail ];then rm fail;exit 1;fi;;
  *"Optional metrics."*) echo "ZRAM0: test";;
  "su -c "*)
    if [ -e denied ];then exit 1;fi
    export PATH="$PWD:$PATH"
    # Only the fixture's test commands run. Rewrite sysfs before invoking a sandboxed shell.
    safe=$(printf '%s' "$cmd" | sed "s|/sys/devices/system/cpu/cpufreq|$PWD/cpu|g")
    /bin/sh -c "$safe";;
  'command -v magisk '*) echo 28000;;
  'if [ -f /data/adb/modules/'*) echo "No status";;
  'for p in /sys/devices/system/cpu/cpufreq/'*) echo "7|300000|2841600|2841600|300000 2745600 2841600|schedutil";;
  *) printf '%s\n' "$cmd" >>unknown; exit 81;;
esac
