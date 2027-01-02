for p in /sys/devices/system/cpu/cpufreq/policy[0-9]*; do
    [ -d "$p" ] || continue
    printf '%s|%s|%s|%s|%s|%s\n' "${p##*policy}" "$(cat "$p/scaling_min_freq")" "$(cat "$p/scaling_max_freq")" "$(cat "$p/cpuinfo_max_freq")" "$(cat "$p/scaling_available_frequencies")" "$(cat "$p/scaling_governor")"
done
