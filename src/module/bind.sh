# Per-device identity. Only the digest leaves the phone.
yaads_identity() {
    serial=$(getprop ro.boot.serialno)
    [ -n "$serial" ] || serial=$(getprop ro.serialno)
    case "$serial" in ''|unknown|UNKNOWN|0123456789ABCDEF|0000000000000000) return 1 ;; esac
    [ "${#serial}" -ge 5 ] || return 1
    fp=$(getprop ro.build.fingerprint)
    inc=$(getprop ro.build.version.incremental)
    product=$(getprop ro.product.device)
    kernel=$(uname -r)
    [ -n "$fp" ] && [ -n "$inc" ] && [ -n "$product" ] && [ -n "$kernel" ] || return 1
    printf '%s\n' "$serial" "$fp" "$inc" "$product" "$kernel" | sha256sum | cut -d ' ' -f 1
}
