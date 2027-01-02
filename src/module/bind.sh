# Per-device identity. Only the digest leaves the phone.
yaads_identity() {
    serial=$(getprop ro.boot.serialno)
    [ -n "$serial" ] || serial=$(getprop ro.serialno)
    case "$(printf %s "$serial" | tr A-Z a-z)" in ''|unknown|0123456789abcdef|0123456789|1234567890|1234567890abcdef|android|default|0000000000000000) return 1 ;; esac
    [ "${#serial}" -ge 5 ] || return 1
    fp=$(getprop ro.build.fingerprint)
    inc=$(getprop ro.build.version.incremental)
    product=$(getprop ro.product.device)
    kernel=$(uname -r)
    [ -n "$fp" ] && [ -n "$inc" ] && [ -n "$product" ] && [ -n "$kernel" ] || return 1
    printf '%s\n' "$serial" "$fp" "$inc" "$product" "$kernel" | sha256sum | cut -d ' ' -f 1
}
