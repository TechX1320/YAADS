# Template tokens are replaced with integers from an observed CPUFreq table.
yaads_cap() {
    p=/sys/devices/system/cpu/cpufreq/policy@ID@
    [ -w "$p/scaling_max_freq" ] || return 11
    [ "$(cat "$p/cpuinfo_max_freq")" = "@MAX@" ] || return 12
    [ "$(cat "$p/scaling_min_freq")" -lt "@NEW@" ] || return 13
    case " $(cat "$p/scaling_available_frequencies") " in
        *" @NEW@ "*) ;;
        *) return 14 ;;
    esac
    [ "$(cat "$p/scaling_max_freq")" = "@MAX@" ] || return 15
    printf '%s\n' '@NEW@' > "$p/scaling_max_freq" || return 16
    [ "$(cat "$p/scaling_max_freq")" = "@NEW@" ] || return 17
}
