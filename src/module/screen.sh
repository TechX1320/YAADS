# The event stream is a hint. Validate current state before every cap.
# Only power_screen_state is selected. No log lines are saved.
umask 077
node=/sys/devices/system/cpu/cpufreq/policy@ID@
owned=0
cycles=0
pipe="$MODDIR/.yaads-events-$$"
release_limit() {
    [ "$owned" = 1 ] || return 0
    owned=0
    # Relinquish control on drift. Never keep fighting the ROM.
    [ "$(cat "$node/scaling_max_freq")" = "@NEW@" ] &&
    [ "$(cat "$node/cpuinfo_max_freq")" = "@MAX@" ] ||
        { status 'limit changed elsewhere; stopped'; return 1; }
    printf '%s\n' '@MAX@' > "$node/scaling_max_freq" &&
    [ "$(cat "$node/scaling_max_freq")" = "@MAX@" ] ||
        { status 'restore unverified; disable and reboot'; return 1; }
    cycles=$((cycles+1))
    status "restored @MAX@ kHz, cycles=$cycles"
}
cleanup() {
    release_limit
    if [ -n "$logger" ]; then kill "$logger" 2>/dev/null; wait "$logger" 2>/dev/null; fi
    rm -f "$pipe"
}
wakefulness() {
    dumpsys power | awk -F= '/^[[:space:]]*mWakefulness=/{print $2;exit}'
}
usable() {
    [ ! -f "$MODDIR/disable" ] && [ ! -f "$MODDIR/remove" ]
}
mkfifo "$pipe" || { status no-fifo; exit 0; }
trap cleanup EXIT
trap 'exit 0' TERM INT HUP
logcat -b events -v raw -T 1 -s power_screen_state:I >"$pipe" 2>/dev/null &
logger=$!
exec 3<"$pipe"
status "screen listener ready, policy@ID@"
while usable; do
    if [ "$owned" = 1 ]; then
        # A bounded recheck covers a missed wake signal. No wake lock or alarm.
        if ! IFS= read -r -t 60 event <&3; then
            kill -0 "$logger" 2>/dev/null || break
            case "$(wakefulness)" in
                Asleep|Dozing) continue ;;
                *) release_limit || exit 0; continue ;;
            esac
        fi
    else
        IFS= read -r event <&3 || break
    fi
    usable || break
    case "$event" in
        '[1,'*) release_limit || exit 0 ;;
        '[0,'*)
            [ "$owned" = 0 ] || continue
            # Ignore a rapid screen toggle, a stale log line or an active display.
            sleep 2
            usable || break
            [ "$(am get-current-user)" = 0 ] || break
            case "$(wakefulness)" in Asleep|Dozing) ;; *) continue ;; esac
            if yaads_cap; then
                owned=1
                status 'screen off, verified @NEW@ kHz'
                case "$(wakefulness)" in Asleep|Dozing) ;; *) release_limit || exit 0 ;; esac
            else
                status "cap skipped or unverified code=$?; reboot if needed"
                exit 0
            fi
            ;;
    esac
done
release_limit || exit 0
status "screen listener stopped, cycles=$cycles"
